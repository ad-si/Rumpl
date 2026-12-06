.PHONY: help
help: makefile
	@tail -n +4 makefile | grep ".PHONY"


.PHONY: format
format:
	cargo clippy --fix --allow-dirty --allow-staged --allow-no-vcs
	cargo fmt


.PHONY: build
build:
	cargo build --release


.PHONY: test
test:
	cargo test -- --show-output


.PHONY: instruments
instruments: build
	@mkdir -p examples/instruments
	@for prog in $$(seq 0 127); do \
		./target/release/rumpl demo $$prog examples/instruments; \
	done
	@./target/release/rumpl demo drums examples/instruments
	@mkdir -p examples/drums
	@for key in $$(seq 27 87); do \
		./target/release/rumpl demo drum:$$key examples/drums; \
	done
	@mkdir -p examples/kits
	@for kit in 0 8 16 24 25 32 40 48 56; do \
		./target/release/rumpl demo kit:$$kit examples/kits; \
	done
	@./target/release/rumpl demo features examples/features


.PHONY: examples
examples: build
	@for mid in examples/instruments/*.mid examples/drums/*.mid \
			examples/kits/*.mid examples/features/*.mid \
			examples/songs/*.mid examples/songs/*.kar examples/songs/*.rmi; do \
		[ -e "$$mid" ] || continue; \
		out="$${mid%.*}.opus"; wav="$${mid%.*}.wav"; \
		if ! ./target/release/rumpl render "$$mid" "$$wav" >/dev/null 2>&1; then \
			echo "skip (render failed): $$mid"; continue; \
		fi; \
		case "$$mid" in \
			examples/features/*) opus="-ac 2 -b:a 96k";; \
			*) opus="-ac 1 -b:a 64k";; \
		esac; \
		ffmpeg -y -loglevel error -i "$$wav" $$opus -c:a libopus "$$out" </dev/null; \
		rm -f "$$wav"; \
		echo "rendered $$mid → $$out"; \
	done


# Feature demos are encoded in stereo (panning, balance and chorus are part of
# what they demonstrate); everything else in mono.

# Render every instrument and drum demo and every example song with FluidSynth
# for side-by-side comparison: `<file>.fluidsynth.opus` next to rumpl's
# `<file>.opus`. The GM SoundFont
# comes from the Nix dev shell ($SOUNDFONT); override it with
# `make examples-fluidsynth SOUNDFONT=/path/to/gm.sf2`. FluidSynth's default
# gain (0.2) is ~11 dB quieter than rumpl's renders; 0.7 roughly level-matches
# them so A/B comparisons aren't biased by loudness.
FLUIDSYNTH_GAIN ?= 0.7
.PHONY: examples-fluidsynth
examples-fluidsynth:
	@[ -f "$(SOUNDFONT)" ] \
		|| { echo "SOUNDFONT not set or missing; enter the Nix dev shell"; exit 1; }
	@for mid in examples/instruments/*.mid examples/drums/*.mid \
			examples/kits/*.mid examples/features/*.mid \
			examples/songs/*.mid examples/songs/*.kar; do \
		[ -e "$$mid" ] || continue; \
		out="$${mid%.*}.fluidsynth.opus"; wav="$${mid%.*}.fluidsynth.wav"; \
		if ! fluidsynth -ni -q -r 44100 -g $(FLUIDSYNTH_GAIN) -F "$$wav" "$(SOUNDFONT)" "$$mid" \
				>/dev/null 2>&1; then \
			echo "skip (fluidsynth failed): $$mid"; continue; \
		fi; \
		case "$$mid" in \
			examples/features/*) opus="-ac 2 -b:a 96k";; \
			*) opus="-ac 1 -b:a 64k";; \
		esac; \
		ffmpeg -y -loglevel error -i "$$wav" $$opus -c:a libopus "$$out" </dev/null; \
		rm -f "$$wav"; \
		echo "rendered $$mid → $$out"; \
	done


.PHONY: install
install:
	cargo install --path .


.PHONY: clean
clean:
	cargo clean
