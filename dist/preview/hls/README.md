# Preview HLS fixture

`plex-transcode.m3u8` and its `.ts` segments are a generated SMPTE test
pattern with a 440 Hz tone. They are used only by the browser preview to
exercise the hls.js branch and the player controls. They are not a Plex
transcode, not a film, and not served by a media server.

Regenerate them with:

```bash
ffmpeg -y -f lavfi -i "smptebars=size=640x360:rate=24" \
  -f lavfi -i "sine=frequency=440:sample_rate=48000" \
  -t 20 -c:v libx264 -preset veryfast -crf 34 -pix_fmt yuv420p \
  -g 48 -keyint_min 48 -sc_threshold 0 -c:a aac -b:a 48k \
  -f hls -hls_time 2 -hls_playlist_type vod \
  -hls_segment_filename "public/preview/hls/plex-transcode-%03d.ts" \
  public/preview/hls/plex-transcode.m3u8
```

The generated files are small, have no third-party media and are safe to
commit.
