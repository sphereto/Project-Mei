import { describe, expect, it } from "vitest";
import { fieldsFor, formFrom, keyNote, settingsFrom, type FormValues, type Settings } from "./aisettings";

const form = (over: Partial<FormValues> = {}): FormValues => ({
  provider: "anthropic",
  model: "",
  baseUrl: "",
  cap: "",
  priceIn: "",
  priceOut: "",
  ...over,
});

describe("settingsFrom", () => {
  it("turns an empty form into defaults (null means 'use the default')", () => {
    expect(settingsFrom(form())).toEqual({
      settings: { provider: "anthropic", model: "", baseUrl: "", monthlyCapUsd: null, priceIn: null, priceOut: null, remember: true },
    });
  });

  it("trims text and reads numbers", () => {
    const r = settingsFrom(form({ model: " m ", baseUrl: " http://localhost:1/v1 ", cap: "2.5", priceIn: "0.25", priceOut: "0" }));
    expect(r).toEqual({
      settings: {
        provider: "anthropic",
        model: "m",
        baseUrl: "http://localhost:1/v1",
        monthlyCapUsd: 2.5,
        priceIn: 0.25,
        priceOut: 0,
        remember: true,
      },
    });
  });

  it("explains bad numbers and a missing choice", () => {
    expect(settingsFrom(form({ cap: "lots" }))).toEqual({ error: "The monthly cap must be a number of dollars, zero or more." });
    expect(settingsFrom(form({ priceIn: "-1" }))).toHaveProperty("error");
    expect(settingsFrom(form({ priceOut: "x" }))).toHaveProperty("error");
    expect(settingsFrom(form({ provider: "" }))).toEqual({ error: "Choose a service." });
  });
});

describe("formFrom", () => {
  it("shows nulls as empty boxes and round-trips", () => {
    const s: Settings = { provider: "openai", model: "m", baseUrl: "u", monthlyCapUsd: 3, priceIn: null, priceOut: 1.5, remember: false };
    const f = formFrom(s);
    expect(f.priceIn).toBe("");
    expect(f.cap).toBe("3");
    expect(settingsFrom(f, s.remember)).toEqual({ settings: s });
  });
});

describe("fieldsFor and keyNote", () => {
  it("shows the boxes only when a service is chosen", () => {
    expect(fieldsFor("off").key).toBe(false);
    expect(fieldsFor("anthropic").key).toBe(true);
    expect(fieldsFor("openai").baseUrl).toBe(true);
  });

  it("is honest about where the key goes", () => {
    expect(keyNote({ hasKey: false, keyStorage: "secure" })).toContain("Windows Credential Manager");
    expect(keyNote({ hasKey: true, keyStorage: "session" })).toContain("memory only");
    expect(keyNote({ hasKey: true, keyStorage: "secure" })).toContain("replace");
  });
});
