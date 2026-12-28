import type { Camera } from './geo';

/** The 3D window looked through last on this screen (Selection grid > From > "as it looks now"); null while none is open. */
export const lastView: { id: string; cam: Camera | null } = { id: '', cam: null };
