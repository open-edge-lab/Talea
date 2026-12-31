<h1 align="center">
  <img src="ui/public/talea.svg" width="72" alt=""><br>
  Talea
</h1>

<p align="center">
  A light Git client with a tree graph, on your desktop or in your browser.<br>
  <a href="README.it.md">Leggi in italiano</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/graph-dark.png">
  <img src="docs/images/graph-light.png" alt="The history of a repository: branches on the left, the graph in the middle, the selected commit on the right">
</picture>

Talea is open source and still young. **Today it does all the work on a repository, from commits to
conflicts and pull requests**: submodules come next. If you would like to help, [you are welcome](#contributing).

## What it does

- Draws the history as a tree. The branch you are on is always the straight line on the left.
- Hides a branch or shows it alone, and searches by text, author, SHA, date and path.
- Shows the changes of a commit, or your local ones, unified or side by side.
- Stages files, blocks and single lines, and creates commits.
- Creates, renames and switches branches, and puts changes aside while you do something else.
- Merges, rebases, copies and reverts commits. If two versions of a file clash, you compose the
  result side by side, line by line.
- Undoes any of these with `Ctrl Z`, bringing back your files exactly as they were.
- Clones, receives and sends. A pull also works with changes that are not in a commit yet: it puts them aside only
  if they are in the way, brings them back in their place, and asks only where you and a colleague changed the
  same lines.
- Connects to GitHub and GitLab: you clone by choosing among your projects, and read, try, propose, review and merge
  pull requests. Whoever writes the commits has the picture of their account.
- Shows the Git commands it runs, as it runs them, with their duration and outcome.
- Stays up to date by itself: a commit made in the terminal shows up right away.
- Speaks English and Italian, light or dark: you choose in the settings.
- Opens repositories you do not trust without running the programs they configure, such as hooks and
  filters. Before the first change it lists them and asks.

The [guide](docs/guide.md) shows how to work with it.

## Why another Git client

- **Light.** The engine is written in Rust and the window uses the web view of your system instead of
  shipping a browser. A history of 13,600 commits shows its first rows in about a quarter of a second, and
  the local service uses 14 MB of memory ([how it was measured](docs/measurements.md)).
- **The same app in two places.** Use the desktop window, or a page that Talea serves over HTTPS to your
  computer only.
- **Your own Git.** Talea runs the `git` you have installed, so it agrees with your terminal.

## Install

The packages are on the [releases page](https://github.com/open-edge-lab/Talea/releases). You also need Git
2.37 or later.

- `Talea-…` installs the window, on Windows 10 and 11, macOS 14.5 or later and Linux.
- `talea-cli-…` is the browser version: a single program, to start with `talea serve --root path/to/your/repositories`.

They are not signed yet, so Windows and macOS warn you the first time. If the package for your system is
missing, you can build it.

## Build it yourself

You need Git 2.37 or later, [Rust](https://rustup.rs), Node.js 22 and the
[system libraries that Tauri requires](https://tauri.app/start/prerequisites/).

```bash
git clone https://github.com/open-edge-lab/Talea.git
cd Talea
npm install
npm run desktop          # the window, in development mode
```

For the browser version:

```bash
npm run build
target/release/talea serve --root path/to/your/repositories
```

The browser opens with a link that signs you in once. It will warn you about the certificate, which Talea
creates on your computer and which is valid only for `localhost`: `talea cert trust` removes the warning.

So far Talea has only been used on Windows 11. On Linux the engine passes its tests but nobody has opened
the window yet, and macOS is untested: if you have one of them, telling us what happens is a great help.

> Keep Git up to date. Before 2.37.5, 2.38.3 and 2.39.1, a flaw in Git itself can let a malicious
> repository run code as soon as it is opened. Others, fixed since 2.56.1, concern cloning.

## What comes next

1. Submodules
2. A search among the lines each commit changed, and through the history of a function
3. A guided review of large pull requests, with the LLM you choose
4. An MCP server, to let an external LLM work on a repository within the limits you set
5. Signed packages, and a service that starts with your computer

## Contributing

Ideas, bug reports, translations and code are all welcome. For a small fix just open a pull request. For
anything bigger open an issue first, so we can agree on how to do it before you spend time on it.

```bash
npm run check            # format, lint and types
npm test                 # tests of the engine and of the interface
```

Code is in English, while comments and documentation are in Italian. If you do not speak Italian, English
is fine there too. The rules of the project are in [CLAUDE.md](CLAUDE.md), in Italian.

## License

[Apache 2.0](LICENSE). Contributions are accepted under the same license.
