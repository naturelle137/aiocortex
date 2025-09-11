# syntax=docker/dockerfile:1
FROM mcr.microsoft.com/devcontainers/rust:1-bullseye

# Install libusb for hidapi native backend
RUN apt-get update \
    && apt-get install -y --no-install-recommends libusb-1.0-0-dev pkg-config \
    && rm -rf /var/lib/apt/lists/*

ENV CARGO_TERM_COLOR=always
