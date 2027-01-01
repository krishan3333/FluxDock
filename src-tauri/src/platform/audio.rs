//! System volume, microphone mute and output level.
//!
//! One thread owns the audio objects. Windows calls back on threads of its own
//! where nothing may block, so callbacks only post a message to that thread.

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};

use windows::{
    core::{implement, w, PCWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{
            eCapture, eConsole, eRender, EDataFlow, ERole,
            Endpoints::{
                IAudioEndpointVolume, IAudioEndpointVolumeCallback,
                IAudioEndpointVolumeCallback_Impl, IAudioMeterInformation,
            },
            IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Impl,
            MMDeviceEnumerator, PlaySoundW, AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE,
            SND_ALIAS, SND_ASYNC,
        },
        System::Com::{CoCreateInstance, CLSCTX_ALL},
    },
};

use super::com::ComGuard;
use crate::{island::Volume, utils::Result};

/// Fast enough to follow a beat; runs only while the visualiser is on screen.
const METER_INTERVAL: Duration = Duration::from_millis(33);
/// Enough readings for silence to travel through the visualiser.
const SILENT_READINGS: u32 = 3;

pub enum AudioEvent {
    Volume(Option<Volume>),
    MicrophoneMuted(Option<bool>),
    /// Loudest sample currently being played, from 0 to 1.
    Level(f32),
}

enum Message {
    Changed,
    DevicesChanged,
    SetVolume(u8),
    SetMuted(bool),
    SetMicrophoneMuted(bool),
    Meter(bool),
}

pub struct Audio(Sender<Message>);

impl Audio {
    /// The thread only ends with the process, so sending cannot usefully fail.
    fn send(&self, message: Message) {
        let _ = self.0.send(message);
    }

    pub fn refresh(&self) {
        self.send(Message::Changed);
    }

    pub fn set_volume(&self, percent: u8) {
        self.send(Message::SetVolume(percent.min(100)));
    }

    pub fn set_muted(&self, muted: bool) {
        self.send(Message::SetMuted(muted));
    }

    pub fn set_microphone_muted(&self, muted: bool) {
        self.send(Message::SetMicrophoneMuted(muted));
    }

    pub fn set_metering(&self, on: bool) {
        self.send(Message::Meter(on));
    }
}

pub fn spawn(handler: impl Fn(AudioEvent) + Send + 'static) -> Result<Audio> {
    let (sender, receiver) = mpsc::channel();
    let callbacks = sender.clone();
    thread::Builder::new().name("audio".into()).spawn(move || {
        let _com = ComGuard::multithreaded();
        if let Err(error) = run(&receiver, callbacks, handler) {
            log::error!("Volume control is unavailable: {error}");
        }
    })?;
    Ok(Audio(sender))
}

fn run(
    receiver: &Receiver<Message>,
    sender: Sender<Message>,
    handler: impl Fn(AudioEvent),
) -> windows::core::Result<()> {
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
    let listener: IMMNotificationClient = DeviceListener(sender.clone()).into();
    unsafe { enumerator.RegisterEndpointNotificationCallback(&listener)? };

    let open = |flow| Endpoint::open(&enumerator, flow, &sender).ok();
    let mut speaker = open(eRender);
    let mut microphone = open(eCapture);
    let mut metering = false;
    let mut silent = 0;

    loop {
        let message = if metering {
            receiver.recv_timeout(METER_INTERVAL)
        } else {
            receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match message {
            Err(RecvTimeoutError::Timeout) => {
                let level = speaker.as_ref().map_or(0.0, Endpoint::level);
                silent = if level < 0.001 { silent + 1 } else { 0 };
                if silent <= SILENT_READINGS {
                    handler(AudioEvent::Level(level));
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(Message::Meter(on)) => {
                metering = on;
                silent = 0;
                continue;
            }
            Ok(Message::SetVolume(percent)) => change(&speaker, |to| to.set_volume(percent)),
            Ok(Message::SetMuted(muted)) => change(&speaker, |to| to.set_muted(muted)),
            Ok(Message::SetMicrophoneMuted(muted)) => {
                change(&microphone, |to| to.set_muted(muted));
            }
            Ok(Message::DevicesChanged) => {
                speaker = open(eRender);
                microphone = open(eCapture);
            }
            Ok(Message::Changed) => {}
        }
        handler(AudioEvent::Volume(
            speaker.as_ref().and_then(Endpoint::read),
        ));
        let muted = microphone.as_ref().and_then(Endpoint::read);
        handler(AudioEvent::MicrophoneMuted(muted.map(|state| state.muted)));
    }
}

fn change(
    endpoint: &Option<Endpoint>,
    action: impl FnOnce(&Endpoint) -> windows::core::Result<()>,
) {
    if let Some(Err(error)) = endpoint.as_ref().map(action) {
        log::warn!("Could not change the volume: {error}");
    }
}

/// The default device in one direction.
struct Endpoint {
    volume: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
    callback: IAudioEndpointVolumeCallback,
}

impl Endpoint {
    fn open(
        enumerator: &IMMDeviceEnumerator,
        flow: EDataFlow,
        sender: &Sender<Message>,
    ) -> windows::core::Result<Self> {
        unsafe {
            let device = enumerator.GetDefaultAudioEndpoint(flow, eConsole)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let meter = device.Activate(CLSCTX_ALL, None)?;
            let callback = VolumeListener(sender.clone()).into();
            volume.RegisterControlChangeNotify(&callback)?;
            Ok(Self {
                volume,
                meter,
                callback,
            })
        }
    }

    /// Fails while the device is being removed; a device change follows.
    fn read(&self) -> Option<Volume> {
        unsafe {
            Some(Volume {
                level: (self.volume.GetMasterVolumeLevelScalar().ok()? * 100.0).round() as u8,
                muted: self.volume.GetMute().ok()?.as_bool(),
            })
        }
    }

    fn level(&self) -> f32 {
        unsafe { self.meter.GetPeakValue() }.unwrap_or(0.0)
    }

    /// Turning the volume up also unmutes, as the volume keys do.
    fn set_volume(&self, percent: u8) -> windows::core::Result<()> {
        unsafe {
            self.volume
                .SetMasterVolumeLevelScalar(f32::from(percent) / 100.0, std::ptr::null())?;
        }
        if percent > 0 && self.read().is_some_and(|volume| volume.muted) {
            self.set_muted(false)?;
        }
        Ok(())
    }

    fn set_muted(&self, muted: bool) -> windows::core::Result<()> {
        unsafe { self.volume.SetMute(muted, std::ptr::null()) }
    }
}

impl Drop for Endpoint {
    fn drop(&mut self) {
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.callback);
        }
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeListener(Sender<Message>);

impl IAudioEndpointVolumeCallback_Impl for VolumeListener_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        let _ = self.0.send(Message::Changed);
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceListener(Sender<Message>);

impl IMMNotificationClient_Impl for DeviceListener_Impl {
    fn OnDefaultDeviceChanged(
        &self,
        _: EDataFlow,
        role: ERole,
        _: &PCWSTR,
    ) -> windows::core::Result<()> {
        // Reported once per role; the others name the same change.
        if role == eConsole {
            let _ = self.0.send(Message::DevicesChanged);
        }
        Ok(())
    }

    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> windows::core::Result<()> {
        Ok(())
    }
}

/// Plays the user's own reminder sound, which they may have turned off.
pub fn chime() {
    let played = unsafe { PlaySoundW(w!("Notification.Reminder"), None, SND_ALIAS | SND_ASYNC) };
    if !played.as_bool() {
        log::warn!("Could not play the reminder sound");
    }
}
