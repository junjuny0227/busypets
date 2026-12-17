/// <reference types="vite/client" />

declare module 'virtual:busypets' {
  export interface SheetMeta {
    fw: number;
    fh: number;
    w: number;
    h: number;
    pivot: [number, number];
    loop: boolean;
    frames: [number, number, number][];
  }
  /** The workspace version in Cargo.toml. */
  export const version: string;
  export const sheets: Record<string, SheetMeta>;
  export const effects: Record<string, SheetMeta>;
}

declare module 'subset-font' {
  export default function subsetFont(
    font: Buffer,
    text: string,
    options?: { targetFormat?: 'sfnt' | 'woff' | 'woff2' | 'truetype' },
  ): Promise<Buffer>;
}
