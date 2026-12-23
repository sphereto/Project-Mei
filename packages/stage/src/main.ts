import { createHost } from "./host";
import { PlaceholderCharacter } from "./placeholder";
import { resolveQuality } from "./presets";
import { Stage } from "./stage";
import { VrmCharacter } from "./vrm";
import type { Character } from "./character";

async function main(): Promise<void> {
  const host = await createHost();
  const options = await host.options();
  // Anything that goes wrong should reach the terminal, because the Stage window shows no console.
  window.addEventListener("error", (e) => host.log(`error: ${e.message}`));
  window.addEventListener("unhandledrejection", (e) => host.log(`unhandled rejection: ${String(e.reason)}`));
  host.log(`renderer started (${navigator.userAgent})`);
  const canvas = document.getElementById("stage") as HTMLCanvasElement;
  const debugCanvas = document.getElementById("debug") as HTMLCanvasElement;
  if (!options.debug) debugCanvas.remove();

  let stage: Stage;
  try {
    stage = new Stage({
      canvas,
      debugCanvas: options.debug ? debugCanvas : null,
      host,
      quality: resolveQuality(options.quality),
      floorMarginPx: options.floorMarginPx,
      size: options.size,
      idlePreview: options.idlePreview,
    });
  } catch (error) {
    host.log(`could not start WebGL: ${String(error)}`);
    throw error;
  }

  const character = await loadCharacter(host);
  host.log(`character: ${character.label}`);
  stage.setCharacter(character);
  await loadClips(host, character);
  // The first frame is drawn at once (the window stays hidden until it exists). She is invisible until the engine
  // says where she is, so she appears in the right place rather than jumping into it.
  stage.start();
  await stage.attachToEngine();
}

/** Puts the user's animation clips into their slots. A file that cannot be used is reported and skipped. */
async function loadClips(host: Awaited<ReturnType<typeof createHost>>, character: Character): Promise<void> {
  for (const slot of await host.listClips()) {
    try {
      await character.addClip(slot, await host.loadClip(slot));
      host.log(`clip loaded: ${slot} (${character.clipSeconds(slot)?.toFixed(1)} s)`);
    } catch (error) {
      host.log(`clip ${slot} was not used: ${String(error)}`);
    }
  }
}

/** Loads the development VRM if there is one, otherwise shows the placeholder figure. */
async function loadCharacter(host: Awaited<ReturnType<typeof createHost>>): Promise<Character> {
  try {
    const bytes = await host.loadModel();
    if (bytes) return await VrmCharacter.fromBuffer(bytes);
  } catch (error) {
    console.error("model could not be loaded, using the placeholder figure:", error);
  }
  return new PlaceholderCharacter();
}

main().catch((error) => console.error("Stage failed to start:", error));
