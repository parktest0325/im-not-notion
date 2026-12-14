// B39/B43. Both views fold exactly the same source range. Offsets are UTF-16.
export interface InlineImage {
  type: "img";
  from: number;
  raw: string;
  alt: string;
  src: string;
  width?: string;
  maxWidth?: string;
}

function readSize(attributes: string) {
  const size: Pick<InlineImage, "width" | "maxWidth"> = {};
  for (const pair of attributes.trim().split(/\s+/)) {
    const match = /^(width|max-width)=(\d+)(px|%)?$/.exec(pair);
    if (!match) return null;
    const n = Number(match[2]);
    if (n === 0 || n > (match[3] === "%" ? 100 : 0xffffffff)) return null;
    size[match[1] === "width" ? "width" : "maxWidth"] = n + (match[3] || "px");
  }
  return size;
}

export function* inlineImages(text: string, imageSizes: boolean): Generator<InlineImage> {
  const image = /!\[([^\]\n]*)\]\(([^)\s]+)(?:[ \t]+"[^"\n]*")?\)/g;
  const attributes = /\{([^{}\n]+)\}/y;
  for (let m; (m = image.exec(text));) {
    const token: InlineImage = { type: "img", from: m.index, raw: m[0], alt: m[1], src: m[2] };
    // Unrecognized suffixes stay in the text, including syntax from other engines.
    if (imageSizes && text[image.lastIndex] === "{") {
      attributes.lastIndex = image.lastIndex;
      const suffix = attributes.exec(text);
      const size = suffix && readSize(suffix[1]);
      if (size) {
        Object.assign(token, size);
        token.raw += suffix[0];
        image.lastIndex = attributes.lastIndex;
      }
    }
    yield token;
  }
}
