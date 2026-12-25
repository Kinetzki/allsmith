import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { expect, it } from "vitest";

import { Tabs, TextInput } from ".";

type Name = "size" | "layers" | "rules";

function Setup() {
  const [open, setOpen] = useState<Name>("size");
  const [text, setText] = useState("");
  return (
    <Tabs<Name>
      accessibleName="Setup"
      open={open}
      onOpen={setOpen}
      tabs={[
        { name: "size", title: "Size", content: <TextInput label="Width" value={text} onChange={setText} /> },
        { name: "layers", title: "Layers", content: "Two layers" },
        { name: "rules", title: "2", label: "Rules, 2 classes", content: "Two classes" },
      ]}
    />
  );
}

const tab = (name: string) => screen.getByRole("tab", { name });
const chosen = () => screen.getAllByRole("tab", { selected: true }).map(({ textContent }) => textContent);
const shown = () => screen.getAllByRole("tabpanel").map(({ textContent }) => textContent);
const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });

it("shows the content of the tab that was clicked, and says which one that is", () => {
  render(<Setup />);
  expect([chosen(), screen.getByRole("tabpanel", { name: "Size" })]).toEqual([["Size"], expect.anything()]);
  fireEvent.click(tab("Layers"));
  expect([chosen(), shown()]).toEqual([["Layers"], ["Two layers"]]);
  fireEvent.click(tab("Rules, 2 classes"));
  expect([chosen(), shown()]).toEqual([["2"], ["Two classes"]]);
});

it("goes on with the arrow keys, from the last to the first and back", () => {
  render(<Setup />);
  tab("Size").focus();
  for (const [key, name] of [
    ["ArrowRight", "Layers"],
    ["ArrowRight", "Rules, 2 classes"],
    ["ArrowRight", "Size"],
    ["ArrowLeft", "Rules, 2 classes"],
  ] as const) {
    press(key);
    expect(document.activeElement).toBe(tab(name));
    expect(tab(name).getAttribute("aria-selected")).toBe("true");
  }
});

it("keeps what was typed in a tab that is left", () => {
  render(<Setup />);
  fireEvent.change(screen.getByLabelText("Width"), { target: { value: "40" } });
  fireEvent.click(tab("Layers"));
  fireEvent.click(tab("Size"));
  expect(screen.getByLabelText<HTMLInputElement>("Width").value).toBe("40");
});
