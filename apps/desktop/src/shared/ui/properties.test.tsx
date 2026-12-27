import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { settle } from "../../../test/support/open";
import {
  Button,
  CheckProperty,
  CountProperty,
  LateRefusals,
  LengthProperty,
  OptionalLengthProperty,
  SelectProperty,
  type Send,
  TextProperty,
} from ".";

const LABEL = "Value";
const field = () => screen.getByLabelText<HTMLInputElement>(LABEL);
const type = (text: string) => fireEvent.change(field(), { target: { value: text } });
const leave = () => fireEvent.blur(field());
const press = (key: string, init: object = {}) => fireEvent.keyDown(field(), { key, ...init });
const reason = () => screen.queryByRole("alert")?.textContent;

const accepts = () => vi.fn<Send<string>>(() => Promise.resolve(undefined));
const refuses = (why = "Not that one.") => vi.fn<Send<string>>(() => Promise.resolve(why));

/** Answers when it is told to, first the first question. */
function answersLater() {
  const waiting: ((refusal: string | undefined) => void)[] = [];
  const send = vi.fn<Send<string>>(() => new Promise((resolve) => waiting.push(resolve)));
  const answer = async (refusal?: string) => {
    waiting.shift()?.(refusal);
    await settle();
  };
  return { send, answer };
}

/** Shows a field. The result tells it what the project has from then on. */
function show(value: string | undefined, send: Send<string>, more: Partial<Parameters<typeof TextProperty>[0]> = {}) {
  const at = (current: string | undefined) => <TextProperty label={LABEL} value={current} send={send} {...more} />;
  const { rerender } = render(at(value));
  return (next: string) => rerender(at(next));
}

describe("a field of the details", () => {
  it.each([
    ["it is left", leave],
    ["Enter is pressed", () => press("Enter")],
  ])("is sent when %s, and not while something is typed", async (_, finish) => {
    const send = accepts();
    show("10k", send);
    type("22");
    type("22k");
    expect(send).not.toHaveBeenCalled();
    finish();
    await settle();
    expect(send.mock.calls).toEqual([["22k"]]);
  });

  it("is sent only once when it is left after Enter", async () => {
    const { send, answer } = answersLater();
    const update = show("10k", send);
    type("22k");
    press("Enter");
    leave();
    update("22k");
    await answer();
    leave();
    expect(send).toHaveBeenCalledTimes(1);
  });

  it.each(["10k", " 10k  "])("is not sent when nothing has changed: %j", (typed) => {
    const send = accepts();
    show("10k", send);
    type("1");
    type(typed);
    leave();
    expect(send).not.toHaveBeenCalled();
    expect(field().value).toBe("10k");
  });

  it("is sent without the spaces around it, and empty when it was emptied", async () => {
    const send = accepts();
    show("10k", send);
    type("  22 k ");
    leave();
    await settle();
    type(" ");
    leave();
    expect(send.mock.calls).toEqual([["22 k"], [""]]);
  });

  it("is not sent when it is left for something that fills it in", async () => {
    const send = accepts();
    show("10k", send, { isLeftFor: (next) => next !== document.body });
    type("22k");
    fireEvent.blur(field(), { relatedTarget: document.body });
    await settle();
    expect([send.mock.calls, field().value]).toEqual([[], "22k"]);
    leave();
    await settle();
    expect(send.mock.calls).toEqual([["22k"]]);
  });

  it("keeps what was typed until the project has it, and then shows what the project says", async () => {
    const { send, answer } = answersLater();
    const update = show("10k", send);
    type("22k");
    press("Enter");
    expect(field().value).toBe("22k");
    update("22 kΩ");
    expect(field().value).toBe("22k");
    await answer();
    expect(field().value).toBe("22 kΩ");
  });

  it("keeps what was refused with the reason, and is sent again only on purpose", async () => {
    const send = refuses();
    show("10k", send);
    type("22k");
    leave();
    await settle();
    expect([field().value, reason()]).toEqual(["22k", "Not that one."]);
    leave();
    await settle();
    expect(send).toHaveBeenCalledTimes(1);
    press("Enter");
    await settle();
    expect(send).toHaveBeenCalledTimes(2);
    type("23k");
    expect(reason()).toBeUndefined();
    leave();
    expect(send).toHaveBeenLastCalledWith("23k");
  });

  it("goes back with Escape: first what was typed, then out of the field", async () => {
    const send = refuses();
    show("10k", send);
    field().focus();
    type("22k");
    press("Enter");
    await settle();
    press("Escape");
    expect([field().value, reason()]).toEqual(["10k", undefined]);
    expect(document.activeElement).toBe(field());
    press("Escape");
    expect(document.activeElement).toBe(document.body);
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("does not lose what is typed while the last answer is on its way", async () => {
    const { send, answer } = answersLater();
    show("10k", send);
    type("22k");
    press("Enter");
    type("23k");
    await answer("Not that one.");
    expect([field().value, reason()]).toEqual(["23k", undefined]);
    leave();
    expect(send.mock.calls).toEqual([["22k"], ["23k"]]);
  });

  it("follows the project as long as nobody types in it", () => {
    const update = show("10k", accepts());
    update("11k");
    expect(field().value).toBe("11k");
    type("22k");
    update("12k");
    expect(field().value).toBe("22k");
  });

  it("sends the value in its latest meaning", () => {
    const [early, late] = [accepts(), accepts()];
    const { rerender } = render(<TextProperty label={LABEL} value="10k" send={early} />);
    type("22k");
    rerender(<TextProperty label={LABEL} value="10k" send={late} />);
    leave();
    expect([early.mock.calls, late.mock.calls]).toEqual([[], [["22k"]]]);
  });

  it("may have several lines, of which Shift and Enter begin a new one", async () => {
    const send = accepts();
    show("One", send, { hasLines: true });
    type("One\ntwo");
    expect(press("Enter", { shiftKey: true })).toBe(true);
    expect(send).not.toHaveBeenCalled();
    // Otherwise the browser would begin a new line as well.
    expect(press("Enter")).toBe(false);
    await settle();
    expect(send.mock.calls).toEqual([["One\ntwo"]]);
  });

  it("says when several things differ, and changes nothing until something is typed", () => {
    const send = accepts();
    show(undefined, send);
    expect([field().value, field().placeholder]).toEqual(["", "Different ones"]);
    leave();
    type("2");
    type("");
    leave();
    expect(send).not.toHaveBeenCalled();
    type("22k");
    leave();
    expect(send.mock.calls).toEqual([["22k"]]);
  });

  it("offers what is known, and other ways to a value, which is sent at once", async () => {
    const send = refuses();
    show("10k", send, {
      suggestions: ["22k", "<b>47k</b>"],
      chooser: (onChoose) => <Button onClick={() => onChoose("47k")}>Choose…</Button>,
    });
    const offered = field().list?.querySelectorAll("option") ?? [];
    expect([...offered].map(({ value }) => value)).toEqual(["22k", "<b>47k</b>"]);
    fireEvent.click(screen.getByRole("button", { name: "Choose…" }));
    await settle();
    expect(send.mock.calls).toEqual([["47k"]]);
    expect([field().value, reason()]).toEqual(["47k", "Not that one."]);
  });
});

describe("a length among the details", () => {
  const show = (send: Send<number>) =>
    render(<LengthProperty label={LABEL} value={1.27} units="millimeters" send={send} />);
  const accepts = () => vi.fn<Send<number>>(() => Promise.resolve(undefined));

  it.each([
    ["2.54", 2.54],
    [" 1/2 in ", 12.7],
  ])("is sent in millimetres: %s", (typed, sent) => {
    const send = accepts();
    show(send);
    type(typed);
    press("Enter");
    expect(send.mock.calls).toEqual([[sent]]);
  });

  it.each(["1.27", "1.270 mm"])("is not sent when it is as long as before: %s", (typed) => {
    const send = accepts();
    show(send);
    type(typed);
    leave();
    expect(send).not.toHaveBeenCalled();
  });

  it("is not sent when it cannot be read, says why, and Escape takes it back", () => {
    const send = accepts();
    show(send);
    type("1,5");
    leave();
    expect([field().value, reason()]).toEqual(["1,5", "Use a dot for decimals."]);
    press("Enter");
    expect(send).not.toHaveBeenCalled();
    press("Escape");
    expect([field().value, reason()]).toEqual(["1.27", undefined]);
  });
});

describe("a length that need not be known", () => {
  const at = (value: number | null, send: Send<number | null>) => (
    <OptionalLengthProperty label={LABEL} units="millimeters" value={value} send={send} placeholder="Not known" />
  );

  it("is sent as unknown when it was emptied, and only then", async () => {
    const send = vi.fn<Send<number | null>>(() => Promise.resolve(undefined));
    const { rerender } = render(at(4, send));
    type("");
    leave();
    await settle();
    expect(send.mock.calls).toEqual([[null]]);
    rerender(at(null, send));
    expect([field().value, field().placeholder]).toEqual(["", "Not known"]);
    type("3");
    type(" ");
    leave();
    expect(send).toHaveBeenCalledTimes(1);
  });

  it("takes 0 for a length, not for an unknown one", async () => {
    const send = vi.fn<Send<number | null>>(() => Promise.resolve("Must be above 0."));
    render(at(null, send));
    type("0");
    leave();
    await settle();
    expect(send.mock.calls).toEqual([[0]]);
    expect([field().value, reason()]).toEqual(["0", "Must be above 0."]);
  });
});

describe("a whole number among the details", () => {
  it("is sent when it is one, and 0 counts as well", async () => {
    const send = vi.fn<Send<number>>(() => Promise.resolve(undefined));
    render(<CountProperty label={LABEL} value={2} send={send} />);
    type("1.5");
    leave();
    expect([send.mock.calls, reason()]).toEqual([[], "Enter a whole number."]);
    type("0");
    leave();
    await settle();
    expect(send.mock.calls).toEqual([[0]]);
  });
});

describe("a choice among the details", () => {
  type Side = "front" | "back";
  const OPTIONS = [{ value: "front", label: "Front" }, { value: "back", label: "Back" }] as const;
  const at = (value: Side | undefined, send: Send<Side>) => (
    <SelectProperty<Side> label={LABEL} value={value} options={OPTIONS} send={send} />
  );
  const list = () => screen.getByLabelText<HTMLSelectElement>(LABEL);
  const choose = (value: string) => fireEvent.change(list(), { target: { value } });

  it("is sent at once, and changes when the project has", async () => {
    const send = vi.fn<Send<Side>>(() => Promise.resolve(undefined));
    const { rerender } = render(at("front", send));
    choose("back");
    await settle();
    expect(send.mock.calls).toEqual([["back"]]);
    expect(list().value).toBe("front");
    rerender(at("back", send));
    expect(list().value).toBe("back");
  });

  it("says why it was refused", async () => {
    render(at("front", () => Promise.resolve("It is locked.")));
    choose("back");
    await settle();
    expect([list().value, reason()]).toEqual(["front", "It is locked."]);
  });

  it("says when several things differ, and offers that no longer when they do not", () => {
    const send = vi.fn<Send<Side>>(() => Promise.resolve(undefined));
    const { rerender } = render(at(undefined, send));
    expect([...list().options].map(({ label }) => label)).toEqual(["Different ones", "Front", "Back"]);
    choose("front");
    expect(send.mock.calls).toEqual([["front"]]);
    rerender(at("front", send));
    expect([...list().options].map(({ label }) => label)).toEqual(["Front", "Back"]);
  });
});

describe("a refusal that comes when the field is gone", () => {
  const isOff = { value: "off", label: "Off" };
  const isOn = { value: "on", label: "On" };

  it.each([
    [
      "a text",
      (send: Send<string>) => <TextProperty label={LABEL} value="off" send={send} />,
      () => (type("on"), leave()),
    ],
    [
      "a choice",
      (send: Send<string>) => <SelectProperty label={LABEL} value="off" options={[isOff, isOn]} send={send} />,
      () => type("on"),
    ],
    [
      "a check mark",
      (send: Send<string>) => <CheckProperty label={LABEL} value={false} send={(value) => send(`${value}`)} />,
      () => fireEvent.click(field()),
    ],
  ])("is told to whoever listens, for %s", async (_, propertyOf, change) => {
    const { send, answer } = answersLater();
    const heard = vi.fn();
    const { rerender } = render(<LateRefusals value={heard}>{propertyOf(send)}</LateRefusals>);
    change();
    await answer("Not that one.");
    expect([heard.mock.calls, reason()]).toEqual([[], "Not that one."]);
    change();
    if (send.mock.calls.length === 1) press("Enter");
    rerender(<LateRefusals value={heard}>{null}</LateRefusals>);
    await answer("Not that one either.");
    expect(heard.mock.calls).toEqual([["Value: Not that one either."]]);
  });

  it.each([
    ["is told as well when nobody can have read it before the field went", 200, [["Value: Not that one."]]],
    ["is not told when it could be read", 2000, []],
  ])("%s", async (_, shownFor, told) => {
    let now = 5000;
    vi.spyOn(performance, "now").mockImplementation(() => now);
    const heard = vi.fn();
    const property = <TextProperty label={LABEL} value="off" send={refuses()} />;
    const { rerender } = render(<LateRefusals value={heard}>{property}</LateRefusals>);
    type("on");
    leave();
    await settle();
    expect([reason(), heard.mock.calls]).toEqual(["Not that one.", []]);
    now += shownFor;
    rerender(<LateRefusals value={heard}>{null}</LateRefusals>);
    expect(heard.mock.calls).toEqual(told);
  });

  it("is not told when it was taken back", async () => {
    const heard = vi.fn();
    const property = <TextProperty label={LABEL} value="off" send={refuses()} />;
    const { rerender } = render(<LateRefusals value={heard}>{property}</LateRefusals>);
    type("on");
    leave();
    await settle();
    press("Escape");
    rerender(<LateRefusals value={heard}>{null}</LateRefusals>);
    expect(heard).not.toHaveBeenCalled();
  });
});

describe("a check mark among the details", () => {
  const tick = () => fireEvent.click(field());

  it("is sent at a click, and changes when the project has", async () => {
    let answer: (refusal: string | undefined) => void = () => undefined;
    const send = vi.fn<Send<boolean>>(() => new Promise((resolve) => (answer = resolve)));
    const at = (value: boolean) => <CheckProperty label={LABEL} value={value} send={send} />;
    const { rerender } = render(at(false));
    tick();
    tick();
    expect(send.mock.calls).toEqual([[true]]);
    expect(field().checked).toBe(false);
    rerender(at(true));
    answer(undefined);
    await settle();
    expect(field().checked).toBe(true);
    tick();
    expect(send).toHaveBeenLastCalledWith(false);
  });

  it("stays as it is after a refusal, says why, and forgets that at the next try", async () => {
    const answers = [Promise.resolve("It is locked."), new Promise<undefined>(() => undefined)];
    render(<CheckProperty label={LABEL} value={false} send={() => answers.shift() ?? Promise.resolve(undefined)} />);
    tick();
    await settle();
    expect([field().checked, reason()]).toEqual([false, "It is locked."]);
    tick();
    await settle();
    expect(reason()).toBeUndefined();
  });
});
