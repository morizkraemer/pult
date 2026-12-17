// The command line's ABC lives in CommandLine (it docks the keyboard to that
// input); the header's ABC key calls it through here.
class CmdKeys {
  abc = $state<(() => void) | null>(null);
  abcOn = $state(false);
}
export const cmdKeys = new CmdKeys();
