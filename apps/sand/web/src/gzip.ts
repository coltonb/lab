/** Bytes put through a compression or decompression stream. */
export const piped = async (
  bytes: Uint8Array,
  through: ReadableWritablePair<Uint8Array, BufferSource>,
) =>
  new Uint8Array(
    await new Response(
      new Blob([new Uint8Array(bytes)]).stream().pipeThrough(through),
    ).arrayBuffer(),
  );
