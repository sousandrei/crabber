FROM oven/bun:1-alpine@sha256:7e147893b5d516a55e86dddb9e2613c9ff255533f43d88ae870f5fc86e897645
WORKDIR /bootstrap
COPY *.mjs ./
COPY lifecycle/*.mjs ./lifecycle/
ENTRYPOINT ["bun"]
