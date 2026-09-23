// Skin helpers: the Doza mannequin (used when a player has no skin) and
// drawing a face avatar from any skin.

const BASE = "#2a2a2f";
const SHADE = "#222226";
const LIGHT = "#34343a";
const EYE = "#c6f432";

/** 64×64 skin: a dark mannequin with two lime pixel eyes. */
export function defaultSkin(): string {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const g = c.getContext("2d")!;
  // Base layers of every body part (standard 64×64 layout).
  const parts: [number, number, number, number, number][] = [
    // x, y, w, h, depth for head, body, right arm, right leg, left arm, left leg
    [0, 0, 8, 8, 8],
    [16, 16, 8, 12, 4],
    [40, 16, 4, 12, 4],
    [0, 16, 4, 12, 4],
    [32, 48, 4, 12, 4],
    [16, 48, 4, 12, 4],
  ];
  for (const [x, y, w, h, d] of parts) {
    g.fillStyle = LIGHT; // top
    g.fillRect(x + d, y, w, d);
    g.fillStyle = SHADE; // bottom
    g.fillRect(x + d + w, y, w, d);
    g.fillStyle = BASE; // sides, front, back
    g.fillRect(x, y + d, d * 2 + w * 2, h);
    g.fillStyle = SHADE;
    g.fillRect(x, y + d, d, h);
  }
  g.fillStyle = BASE;
  g.fillRect(8, 8, 8, 8); // face
  g.fillStyle = EYE;
  g.fillRect(9, 12, 2, 1);
  g.fillRect(13, 12, 2, 1);
  return c.toDataURL("image/png");
}

let cachedDefault: string | null = null;
export function fallbackSkin(): string {
  cachedDefault ??= defaultSkin();
  return cachedDefault;
}

/** Draws the face (plus hat layer) of `skinUrl` onto `canvas`. */
export function drawHead(canvas: HTMLCanvasElement, skinUrl: string | null) {
  const g = canvas.getContext("2d");
  if (!g) return;
  const img = new Image();
  img.onload = () => {
    g.imageSmoothingEnabled = false;
    g.clearRect(0, 0, canvas.width, canvas.height);
    g.drawImage(img, 8, 8, 8, 8, 0, 0, canvas.width, canvas.height);
    g.drawImage(img, 40, 8, 8, 8, 0, 0, canvas.width, canvas.height);
  };
  img.src = skinUrl ?? fallbackSkin();
}
