import manifest from '../../../Cargo.toml?raw';

// Read the package version rather than maintaining another version field.
const match = manifest.match(/^version\s*=\s*"([^"]+)"/m);
if (!match) throw new Error('Cannot read Quix version from Cargo.toml');
export const version = match[1];
