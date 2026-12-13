# Remya file icons

Import `package:remya_file_icons/remya_file_icons.dart` and render
`FileIconTile(basename: name, isDirectory: isDirectory)`. Pass a basename,
without its parent path. Named folders, expanded folders and compound file
extensions are resolved locally. Tiles load the manifest and seed colors on
demand. Call `await FileIconAssets.ensureLoaded()` after Flutter initializes
to preload both.

For matching tints, add `RemyaSourceSeed(theme.seedColor)` to the app theme
extensions alongside existing extensions. Without it, the palette uses the
primary color. Register the [Material Icon Theme license](assets/material_icon_theme/LICENSE)
with Flutter's `LicenseRegistry` using `rootBundle.loadString(FileIconAssets.licenseAsset)`.

## Updating icons

From this package directory, run `npm ci`, then `npm run sync-icons` to
regenerate the bundled SVGs, normalized manifest, palette seeds and metadata.
Keep manual seed corrections in `tool/material_icon_seed_overrides.json`.

```sh
npm run sync-icons -- --check
fvm flutter pub get --enforce-lockfile
fvm flutter analyze --no-pub
fvm flutter test --no-pub
```
