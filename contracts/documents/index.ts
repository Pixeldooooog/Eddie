import { number, string } from "../files/index.js";
import { type Location, object } from "../workspace/index.js";
export type Mode = "preview" | "pinned" | "readOnly" | "chunk" | "full";
export const encodings = {
  utf8: "UTF-8",
  utf16Le: "UTF-16 LE",
  utf16Be: "UTF-16 BE",
  latin1: "ISO-8859-1",
  gb18030: "GB18030",
};
export type Encoding = keyof typeof encodings;
export const endings = { lf: "LF", crLf: "CRLF", cr: "CR", mixed: "混合" };
export type Format = { encoding: Encoding; bom: boolean; ending: keyof typeof endings };
export interface Revision {
  id: string;
  stamp: string;
  size: number;
  digest: string;
}
export type Position = { line: number; utf16: number };
export type Span = { start: Position; end: Position };
export type Snapshot = {
  location: Location;
  disk: Revision;
  documentVersion: number;
  contentId: string;
  ranges: Span[];
  dirty: boolean;
};
export interface Document {
  version: 1;
  disk: Revision;
  text: string;
  format: Format;
  lease: string | null;
  owner: string | null;
}
export type Opened =
  | { kind: "text"; document: Document }
  | ({ size: number; stamp: string } & (
      | { kind: "large"; reason: string }
      | { kind: "binary" }
      | { kind: "encoding" }
    ));
export interface Edit {
  location: Location;
  lease: string;
  disk: Revision;
  documentVersion: number;
  format: Format;
  text: string;
}
export type Saved = Pick<Edit, "disk" | "documentVersion" | "format"> & { version: 1 };
export type Recovery = Saved & { id: string; root: string; path: string; at: number; text: string };
export function revision(v: unknown): v is Revision {
  return (
    object(v) &&
    string(v.id) &&
    string(v.stamp) &&
    number(v.size) &&
    string(v.digest) &&
    /^[0-9a-f]{64}$/.test(v.digest)
  );
}
export function format(v: unknown): v is Format {
  return (
    object(v) &&
    typeof v.bom === "boolean" &&
    string(v.encoding) &&
    Object.hasOwn(encodings, v.encoding) &&
    string(v.ending) &&
    Object.hasOwn(endings, v.ending)
  );
}
export function documentData(v: unknown): v is Document {
  return (
    object(v) &&
    v.version === 1 &&
    revision(v.disk) &&
    string(v.text) &&
    format(v.format) &&
    (v.lease === null || string(v.lease)) &&
    (v.owner === null || string(v.owner))
  );
}
export function opened(v: unknown): v is Opened {
  return (
    object(v) &&
    (v.kind === "text"
      ? documentData(v.document)
      : number(v.size) &&
        string(v.stamp) &&
        (v.kind === "binary" || v.kind === "encoding" || (v.kind === "large" && string(v.reason))))
  );
}
export function saved(v: unknown): v is Saved {
  return (
    object(v) &&
    v.version === 1 &&
    revision(v.disk) &&
    format(v.format) &&
    number(v.documentVersion)
  );
}
export function recovery(v: unknown): v is Recovery {
  return (
    object(v) &&
    string(v.id) &&
    string(v.root) &&
    string(v.path) &&
    string(v.text) &&
    number(v.at) &&
    saved(v)
  );
}
