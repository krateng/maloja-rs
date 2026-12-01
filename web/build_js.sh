cd ./gleam
gleam build
esbuild ./frontend.mjs --bundle --format=esm --outfile=../static/maloja.js