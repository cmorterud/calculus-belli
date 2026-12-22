// Reads a shared replay and draws its picture (src/plan.ts). A Durable Object only because it
// needs the time: unpacking a long replay and drawing take some 100 ms of processor time, which
// the free Workers plan allows a Durable Object (30 s a request) and not a Worker (10 ms). It
// stores nothing. One instance per replay, so that shares do not wait for each other.

import { DurableObject } from "cloudflare:workers";
import { initWasm, Resvg } from "@resvg/resvg-wasm";
import resvgWasm from "@resvg/resvg-wasm/index_bg.wasm";
import regular from "../../assets/fonts/IBMPlexSans-Regular.ttf";
import semiBold from "../../assets/fonts/IBMPlexSans-SemiBold.ttf";
import { draw, planOf, WIDTH } from "./plan";
import { factsOf, matchLength, readReplay, type ReplayEnv, type ReplayFacts } from "./replays";

let ready: Promise<void> | undefined;

export interface Pressed {
  facts: ReplayFacts;
  /** The picture, a PNG, or none if it could not be drawn: the replay is shared without. */
  picture: Uint8Array | null;
}

export class ReplayPress extends DurableObject<ReplayEnv> {
  /** Checks a replay and draws it, for the page at `address`. */
  async press(bytes: Uint8Array, address: string, siteName: string): Promise<Pressed | { error: string }> {
    let facts: ReplayFacts;
    let ticks: unknown[];
    try {
      const replay = await readReplay(bytes);
      facts = factsOf(replay);
      ticks = replay.ticks;
    } catch (error) {
      return { error: error instanceof Error ? error.message : String(error) };
    }
    try {
      const picture = await this.picture(facts, ticks, address, siteName);
      return { facts: { ...facts, drawn: true }, picture };
    } catch (error) {
      console.error("a shared replay's picture could not be drawn:", error);
      return { facts, picture: null };
    }
  }

  private async picture(facts: ReplayFacts, ticks: unknown[], address: string, siteName: string): Promise<Uint8Array> {
    const plan = planOf(ticks, facts.players.map((player) => player.team), facts.size);
    // The skirmish map's hills change with its seed, so its picture is of another match's.
    const map = facts.size === null || facts.picture === "maps/skirmish.png" ? null : await this.map(facts.picture);
    const svg = draw(facts, plan, matchLength(facts.ticks), siteName, address, map);
    await (ready ??= initWasm(resvgWasm));
    const resvg = new Resvg(svg, { fitTo: { mode: "width", value: WIDTH }, font: { fontBuffers: [new Uint8Array(regular), new Uint8Array(semiBold)], defaultFontFamily: "IBM Plex Sans" } });
    try {
      const image = resvg.render();
      const png = image.asPng();
      image.free();
      return png;
    } finally {
      resvg.free();
    }
  }

  /** One of the site's own map pictures, as a data address. */
  private async map(path: string): Promise<string | null> {
    const response = await this.env.ASSETS?.fetch(`https://site/${path}`);
    if (!response?.ok || !response.headers.get("content-type")?.startsWith("image/png")) return null;
    const bytes = new Uint8Array(await response.arrayBuffer());
    let text = "";
    for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return `data:image/png;base64,${btoa(text)}`;
  }
}
