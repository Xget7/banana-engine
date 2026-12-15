// The environment for the Rust tools (rustfmt, cargo). Rustup installs them in $CARGO_HOME/bin,
// ~/.cargo/bin by default, and puts that folder on PATH only through the login shell's profile:
// hooks started by an editor or an agent's app inherit a PATH without it and fail to find rustfmt.
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, join } from 'node:path';

const bin = join(process.env.CARGO_HOME || join(homedir(), '.cargo'), 'bin');
const path = process.env.PATH || '';
export const rustEnv =
  existsSync(bin) && !path.split(delimiter).includes(bin)
    ? { ...process.env, PATH: path + delimiter + bin }
    : process.env;
