# The published server image (ghcr.io/collyn/lunaris-server), amd64 and
# arm64: the static binaries the release already builds
# (lunaris-server-linux-{x86_64,aarch64}), nothing compiled here. A Synology
# NAS, x86 or ARM, pulls it from Container Manager (docs/synology.md).
#
# The context is a folder with bin/amd64/lunaris-server,
# bin/arm64/lunaris-server and LICENSE (release.yml, docker-image job):
#   docker buildx build --platform linux/amd64,linux/arm64 -f scripts/packaging/docker/Dockerfile <context>
#
# To build from the sources instead, or with the server gateway's agent: the
# Dockerfile at the top of the repository.
FROM debian:bookworm-slim
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY bin/${TARGETARCH}/lunaris-server /usr/local/bin/lunaris-server
COPY LICENSE /usr/share/doc/lunaris/LICENSE

ENV SERVER_PORT=8090 \
    LUNARIS_DATA_DIR=/data \
    RUST_LOG=info
VOLUME /data
EXPOSE 8090 8443 3478/udp 49160-49260/udp
ENTRYPOINT ["/usr/local/bin/lunaris-server"]
CMD ["run"]
