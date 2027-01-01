//! Adapted from PixelPerch (https://github.com/Rover1218/PixelPerch), MIT, Copyright (c) 2026 Rover1218.
//!
//! Writes pictures as the pages of a PDF: each page is one JPEG, edge to edge.

pub struct Page {
    pub jpeg: Vec<u8>,
    /// In pixels.
    pub size: (u32, u32),
}

/// The long side of an A4 sheet in points, so that pages print at a usual size.
const LONG_SIDE: f32 = 842.0;

/// In points, and in the shape of the picture.
fn page_size((width, height): (u32, u32)) -> (f32, f32) {
    let scale = LONG_SIDE / width.max(height).max(1) as f32;
    (width.max(1) as f32 * scale, height.max(1) as f32 * scale)
}

/// The whole file. The catalogue comes first and then the list of pages. After
/// them come three objects for each page: itself, what is drawn on it, and its
/// picture.
pub fn write(pages: &[Page]) -> Vec<u8> {
    let mut file: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut starts = Vec::new();
    let mut object = |parts: &[&[u8]]| {
        starts.push(file.len());
        file.extend(format!("{} 0 obj\n", starts.len()).bytes());
        parts.iter().for_each(|part| file.extend_from_slice(part));
        file.extend_from_slice(b"\nendobj\n");
    };
    object(&[b"<< /Type /Catalog /Pages 2 0 R >>"]);
    let count = pages.len();
    let kids: String = (0..count)
        .map(|index| format!("{} 0 R ", 3 + index * 3))
        .collect();
    object(&[format!("<< /Type /Pages /Count {count} /Kids [{kids}] >>").as_bytes()]);
    for (index, page) in pages.iter().enumerate() {
        let (width, height) = page_size(page.size);
        let (drawing, picture) = (4 + index * 3, 5 + index * 3);
        let about = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.2} {height:.2}] \
             /Contents {drawing} 0 R /Resources << /XObject << /P {picture} 0 R >> >> >>"
        );
        object(&[about.as_bytes()]);
        let draw = format!("q {width:.2} 0 0 {height:.2} 0 0 cm /P Do Q");
        let drawing = format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len());
        object(&[drawing.as_bytes()]);
        let about = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            page.size.0,
            page.size.1,
            page.jpeg.len()
        );
        object(&[about.as_bytes(), &page.jpeg, b"\nendstream"]);
    }
    let table = file.len();
    let entries = starts.len() + 1;
    let mut end = format!("xref\n0 {entries}\n0000000000 65535 f \n");
    for start in &starts {
        end.push_str(&format!("{start:010} 00000 n \n"));
    }
    end.push_str(&format!(
        "trailer\n<< /Size {entries} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    ));
    file.extend(end.bytes());
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(file: &[u8], text: &str) -> usize {
        let text = text.as_bytes();
        file.windows(text.len())
            .position(|part| part == text)
            .expect("it should be there")
    }

    #[test]
    fn pages_have_the_shape_of_their_picture_at_a_printable_size() {
        assert_eq!(page_size((4000, 2000)), (842.0, 421.0));
        assert_eq!(page_size((100, 200)), (421.0, 842.0));
    }

    #[test]
    fn the_table_points_at_every_object() {
        let page = || Page {
            jpeg: vec![0xff, 0xd8, 0xff, 0xd9],
            size: (40, 20),
        };
        let file = write(&[page(), page()]);
        assert!(file.starts_with(b"%PDF-1.4") && file.ends_with(b"%%EOF\n"));
        let table = find(&file, "xref\n0 9\n");
        assert!(find(&file, &format!("startxref\n{table}\n")) > table);
        // After the heading and the entry that is free. Each has 20 bytes.
        let entries = &file[table + 9 + 20..];
        for index in 0..8 {
            let digits = std::str::from_utf8(&entries[index * 20..][..10]).unwrap();
            let start: usize = digits.parse().unwrap();
            let object = format!("{} 0 obj", index + 1);
            assert!(file[start..].starts_with(object.as_bytes()));
        }
    }
}
