# Resources

References we use while building Fever, grouped by topic. Add a link when it actually helped you, with a line saying what it's good for.

Fever is original and MIT-licensed. Read anything here to learn ideas, but don't copy code, names, artwork or samples unless their license allows it (see the notes on each item).

## Browser audio

- [Web Audio API (MDN)](https://developer.mozilla.org/en-US/docs/Web/API/Web_Audio_API): overview of `AudioContext`, nodes and timing.
- [Using AudioWorklet (MDN)](https://developer.mozilla.org/en-US/docs/Web/API/Web_Audio_API/Using_AudioWorklet): how `AudioWorkletProcessor` and `process()` work. Our engine runs here (`web/src/worklet/processor.ts`).
- [Web Audio API spec (W3C)](https://www.w3.org/TR/webaudio/): the exact rules, such as the 128-sample render quantum.
- [WebAssembly JavaScript interface (MDN)](https://developer.mozilla.org/en-US/docs/WebAssembly/JavaScript_interface): `WebAssembly.compile`, `Instance` and `Memory`, which we use to load the engine and read its output buffer.

## Rust and WebAssembly

- [The Rust Programming Language](https://doc.rust-lang.org/book/): the official book. Start here for ownership, traits and generics.
- [The Rustonomicon](https://doc.rust-lang.org/nomicon/): what `unsafe` really promises. Read it before touching the `EngineCell` global in `engine/src/lib.rs`.
- [`wasm32-unknown-unknown` target notes](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html): the target we build with plain `cargo` (no wasm-bindgen).
- [Unsafe attributes (Rust 2024 edition guide)](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-attributes.html): why our exports use `#[unsafe(no_mangle)]`.

## DSP (making and shaping sound)

- [Julius O. Smith's online books (CCRMA, Stanford)](https://ccrma.stanford.edu/~jos/): filters, physical modeling and spectral audio, all free.
  - [Karplus-Strong algorithm](https://ccrma.stanford.edu/~jos/pasp/Karplus_Strong_Algorithm.html): a plucked-string sound, a candidate for the synthesized guitar (#4).
- [The Scientist and Engineer's Guide to DSP](https://www.dspguide.com/): a free textbook covering sampling, filters and the FFT from the basics.
- [Audio EQ Cookbook (W3C)](https://www.w3.org/TR/audio-eq-cookbook/): the standard biquad filter formulas (EQ, low-pass, high-pass), for the mixer and effects (#9).
- [musicdsp.org](https://www.musicdsp.org/): an archive of community DSP code snippets. Check each snippet's license before using it, and prefer reimplementing from the idea.

## Tools in this repo

- [Parcel: JavaScript and workers](https://parceljs.org/languages/javascript/): includes the `worklet:` import scheme we use for the AudioWorklet.
- [Solid docs](https://docs.solidjs.com/): signals, `For` and `Show`, which the UI uses.

## Samples

- [Freesound](https://freesound.org/): filter by **License → Creative Commons 0** (see #3).
- [CC0 1.0 deed](https://creativecommons.org/publicdomain/zero/1.0/): what CC0 allows. It's the only sample license we accept for files committed to this repo.

## Workflow inspiration (pattern-based DAWs)

Watch these to see how producers actually build beats, then design Fever's own version. Don't copy another DAW's names, layout or artwork. Several of these links come from [awesome-fl-studio](https://github.com/m9/awesome-fl-studio).

- [Official FL Studio YouTube channel](https://www.youtube.com/@FL_STUDIO), [In The Mix](https://www.youtube.com/channel/UCIcCXe3iWo6lq-iWKV40Oug), [SeamlessR](https://www.youtube.com/user/SeamlessR): tutorials on step sequencing, the piano roll, arrangement and mixing. Watch the relevant ones before designing #7, #8 and #9.
- [r/FL_Studio](https://www.reddit.com/r/FL_Studio/) and the [official FL Studio users forum](https://forum.image-line.com/viewforum.php?f=100): real users' questions and complaints, a good signal for which features matter.
- [LMMS](https://lmms.io/): an open-source pattern-based DAW. **It's GPL-licensed, so read it for ideas but don't copy its code** into this MIT project.
