The first test version of omegaTerm. It is only for trying out installing and updating.

Install steps for macOS and Windows are in the [README](https://github.com/omega123456/OmegaTerm#installing-it).

## Measured

| Target | Mac | Windows PC |
|---|---|---|
| Typing: 8 ms or less from key press to drawn frame (median, four panes) | 3.5 ms, off screen | NOT MEASURED YET |
| Start: first command line within 1 second on a second launch | 0.14 s | NOT MEASURED YET |
| Idle: no measurable processor use with eight idle panes | less than 0.01 s in 20 s | NOT MEASURED YET |
| Memory: 150 MB or less with one tab | 113 MB, or 129 MB with its shells | NOT MEASURED YET |
| Heavy output: a key reaches the program within 50 ms while 100,000 lines are printing | less than 2 ms | NOT MEASURED YET |
| Download: 50 MB or less | 16.1 MB | NOT MEASURED YET |

The Mac is an Apple M5 Pro with 64 GB of memory and macOS 26.6.

- Typing comes from 192 keys in the `typing_and_drawing` benchmark. The Mac's screen was locked, so the window was drawn off screen. The time for a real screen is not measured yet.
- Start, idle use and memory come from `pnpm app:measure` with the packaged app. That build compiled its shaders at start, which the released app doesn't do. The start counts from the beginning of omegaTerm's own code.
- Heavy output comes from the engine's `heavy_output` test in a development build, repeated ten times. It looks once per millisecond if the key has arrived, and it doesn't include the window.
- The download is the size of a `.dmg` that was packaged on the same Mac.
