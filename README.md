<img src="docs/brand/cover.png" alt="magpie: Keeps and finds your references." width="100%">

**Magpie keeps and finds images, videos, audio, fonts, and 3D models.** You drop the file, organize it if you want, and find it later by what it shows, even without a tag.

The magpie is black and white, with blue on its wings, and is known for collecting shiny things.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/mosaic-dark.svg"><img src="docs/brand/icons/mosaic-light.svg" width="20" height="20" alt=""></picture>&nbsp; What it will do

| Part | What it does |
| :- | :- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/import-dark.svg"><img src="docs/brand/icons/import-light.svg" width="20" height="20" alt=""></picture> **Add** | Drop, paste, or bring from Firefox or Eagle |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/folder-dark.svg"><img src="docs/brand/icons/folder-light.svg" width="20" height="20" alt=""></picture> **Organize** | Folders, smart folders, tags, and notes |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/meaning-dark.svg"><img src="docs/brand/icons/meaning-light.svg" width="20" height="20" alt=""></picture> **Find** | "cats" finds photos of cats that do not have that word anywhere |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/mosaic-dark.svg"><img src="docs/brand/icons/mosaic-light.svg" width="20" height="20" alt=""></picture> **View** | Mosaic, grid, and list, with a preview of each kind |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/code-dark.svg"><img src="docs/brand/icons/code-light.svg" width="20" height="20" alt=""></picture> **Work with your agent** | A CLI tells the AI agent what you selected |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/trash-dark.svg"><img src="docs/brand/icons/trash-light.svg" width="20" height="20" alt=""></picture> **Protect** | A 30-day Trash, with a warning if a page uses the file |

Everything stays on your computer.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/task-dark.svg"><img src="docs/brand/icons/task-light.svg" width="20" height="20" alt=""></picture>&nbsp; Status

Magpie is being built on [Rookery](https://github.com/PHMFG/rookery), the base of the apps. You can already drop files and folders on the window, choose them with Import, or paste a copied image, and see the items in the mosaic, the grid, or the list, in light and dark. The original file stays where it was. What you delete spends 30 days in Trash, and you can put it back. Folders are in the sidebar, one inside another, and an item can be in several without taking more space. A double-click or Enter opens an item in a dark window, with zoom up to the real size, and the arrows go to the next one. Tags and search come next: [what is missing](https://github.com/PHMFG/magpie/issues).

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/library-dark.jpg"><img src="docs/images/library-light.jpg" alt="The Magpie window with 2,481 test items in the mosaic, the sidebar with the folders, and the summary on the right" width="100%"></picture>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/code-dark.svg"><img src="docs/brand/icons/code-light.svg" width="20" height="20" alt=""></picture>&nbsp; Run it on your Mac

There is no app to download yet. To build it from the code:

```bash
git clone https://github.com/PHMFG/magpie
```

```bash
cd magpie && cargo run --release -p magpie -- --library LIBRARY_FOLDER
```

Without `--library`, Magpie opens the last library you used. If there is none, it creates one in `Pictures/by ph Library` when you choose or drop your first files.

To check the code before you send a change:

```bash
git config core.hooksPath .githooks && cargo xtask verify
```

### If you used Magpie before December 28, 2026

A library made before Rookery `v0.3.0` does not open in this version, and it is not converted. What you see depends on how you open Magpie:

- **Without `--library`, Magpie starts empty**, as on the first run, and does not mention the old library. Your files are still there, unchanged, in `Pictures/Biblioteca by ph` or in the folder you had chosen.
- **With `--library` and the old folder**, Magpie says that a test version made the library, and changes nothing in it.

To see the old library, use the last Magpie that opens it, in a separate copy of the code:

```bash
git clone https://github.com/PHMFG/magpie magpie-old
```

```bash
cd magpie-old && git checkout 3b43abc && cargo run --release -p magpie -- --library "$HOME/Pictures/Biblioteca by ph"
```

Folders and tags do not move from one library to the other. Add the files again to the new one.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/brand/icons/color-dark.svg"><img src="docs/brand/icons/color-light.svg" width="20" height="20" alt=""></picture>&nbsp; The brand

A single color, always flat. In light mode, the whole window is blue. In dark mode, the blue stays on the plate behind the name.

<img src="docs/brand/palette.png" alt="Blue #005DFF, white #FFFFFF, and blue on dark #7DA9FF" width="432">

<a href="https://github.com/PHMFG/rookery"><img src="docs/brand/made-with-rookery.svg" alt="made with rookery" width="217"></a>

## The family

<table><tr><td width="33%"><a href="https://github.com/PHMFG/rookery"><img src="docs/brand/family/rookery.png" alt="rookery"></a><br>The Rust base</td><td width="33%"><a href="https://github.com/PHMFG/magpie"><img src="docs/brand/cover.png" alt="magpie"></a><br>Keeps and finds your references</td><td width="33%"><a href="https://github.com/PHMFG/weaver"><img src="docs/brand/family/weaver.png" alt="weaver"></a><br>Notes you weave your own way</td></tr></table>

## License

The code is public, but it is not open source. A person may use and modify it only for personal use. A company may install and host it for its own use, without modifying it. No one may distribute it, sell it, or offer it as a service. The text that counts is in [LICENSE](LICENSE).
