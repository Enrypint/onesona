# Build from the repository root: docker build -f site/Dockerfile -t onesona-site .
FROM node:24-slim AS build
WORKDIR /onesona
COPY site/package.json site/package-lock.json site/
RUN npm ci --prefix site
COPY app/window/icons app/window/icons
COPY docs docs
COPY games games
COPY site site
RUN npm run build --prefix site

FROM caddy:2
COPY site/Caddyfile /etc/caddy/Caddyfile
COPY --from=build /onesona/site/dist /site
