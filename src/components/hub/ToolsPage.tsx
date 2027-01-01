import { useEffect } from "react";
import { watchTools } from "../../stores/toolsStore";
import { Section } from "./parts";
import { ColorTile } from "./tools/ColorTile";
import { ConvertTile } from "./tools/ConvertTile";
import { Screenshots } from "./tools/Screenshots";
import { TextTile } from "./tools/TextTile";

export default function ToolsPage() {
  useEffect(watchTools, []);
  return (
    <>
      <Section>
        <ConvertTile />
      </Section>
      <Screenshots />
      <div className="grid grid-cols-2 gap-3">
        <ColorTile />
        <TextTile />
      </div>
    </>
  );
}
