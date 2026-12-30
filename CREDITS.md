# Credits

## DIYPets

This project vendors a small subset of the [DIYPets](https://github.com/smresponsibilities/diypets) codebase:

- `src/vendor/squash.rs` — `SquashSpring` and `apply_squash_nearest`
- `src/vendor/photo_pixel.rs` — the photo-to-pixel-sprite pipeline (`kuwahara_filter`, `extract_adaptive_oklab_palette`, `photo_to_pixel_sprite`) and its pixel-core helpers (`rgb_to_oklab`, `oklab_dist_sq`, `clean_fringe_and_specks`, `repair_silhouette_outline`)

DIYPets is dual-licensed under MIT OR Apache-2.0. Copyright and full license text:

- MIT: <https://github.com/smresponsibilities/diypets/blob/main/LICENSE-MIT>
- Apache-2.0: <https://github.com/smresponsibilities/diypets/blob/main/LICENSE>

The vendored files retain their provenance comments; function bodies are kept faithful to upstream.
