# Marquee Self-Hosted

Marquee Self-Hosted is a separate self-hosted, multi-user product for a homelab. It is not a refactor of the Marquee desktop app.

The product goal, approved decisions and boundaries are in [docs/PRODUCT-CHARTER.md](docs/PRODUCT-CHARTER.md).

Status: 21 slices accepted and pushed to the private repo, latest `aca70bd` on `origin/main`. 12 local unpushed commits through `eb28441` cover native playback, the extension web API and the final real playback proof. No release, tag, image or publish exists. The extension web API plan is complete, and a real Iron Man movie played through the product Play button. The private repo is `graynb25/marquee-self-hosted`; the release repo `graynb25/marquee-releases` has nothing published.

## Self-host today

- Build locally from the `Dockerfile` (`docker build -t marquee-self-hosted:local .`), or run `pnpm build` plus `cargo build --release` (server manifest `src-tauri/Cargo.toml`) and run the headless server binary.
- Set the required `APP_SECRET_KEY` and `FRONT_PROXY_SHARED_SECRET` from the host environment or an untracked env file. Names only go in tracked files, never values.
- Put one trusted front proxy in front of the app. It does sign in and injects `Remote-User` plus the proof header. That proxy is not shipped in this repo; you supply it.
- Mount a `/data` volume. It holds `marquee.db` and the encrypted secret store (`marquee-secret-store.json`). Back it up as one unit.
- Each user sets their own TMDB key in Settings. TMDB keys are per-user, not deployment secrets.
- Keep the app on an internal network only and do not publish the app port. `compose.example.yaml` has no `ports` section for the app on purpose; the front proxy joins the same internal network as the only path in.

No image is published. The compose smoke used a proxy stand-in (a curl container on the same internal network), not a real front proxy, and only `linux/amd64` was built and run. See [docs/CONTAINER-PACKAGING.md](docs/CONTAINER-PACKAGING.md) for build stages, environment variables and the smoke limits.
