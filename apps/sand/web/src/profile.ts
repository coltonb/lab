// Who is playing, as this browser remembers it. Other pages of the site share its
// storage, so the keys say whose they are.
const NAME = "sand.nickname";
const ID = "sand.player";

// A browser may refuse to store anything, and then it is asked for again.
function read(key: string): string {
  try {
    return localStorage.getItem(key) ?? "";
  } catch {
    return "";
  }
}

function write(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Kept until the page is closed.
  }
}

/** As stored, so still to be cleaned. */
export const savedName = () => read(NAME);
export const saveName = (name: string) => write(NAME, name);

/** A number made up once for this browser, to colour its player by. */
export function playerId(): number {
  const saved = read(ID);
  if (/^\d{1,10}$/.test(saved) && Number(saved) < 2 ** 32) return Number(saved);
  const [id = 0] = crypto.getRandomValues(new Uint32Array(1));
  write(ID, String(id));
  return id;
}
