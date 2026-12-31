// What a page says of a connection, in Vietnamese and in English.

/** Every sentence of `words` that tells of a connection as a state, and neither denies it nor makes it a condition. */
export const claims = (words) => words.split(/(?<=[.?!])\s+|\n+/).filter((s) => /đã (được )?(kết )?nối|đang (kết )?nối (với|tới)|\b(is|are|now|already|been) connected\b/i.test(s) && !/không|chưa|khi|sau|nếu|\b(not|whether|if|once|after|when|until|cannot)\b/i.test(s)).map((s) => s.trim());
