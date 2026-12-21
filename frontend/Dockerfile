# Imagen "web": compila la SPA y la sirve con Caddy (HTTPS automático, ver deploy/caddy/).
FROM node:24-alpine AS build
WORKDIR /app
# pnpm en la versión de `packageManager` de package.json.
RUN corepack enable
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
# Vacía = la API está en el mismo dominio (modo A). Con el frontend aparte, la URL de la API.
ARG VITE_API_URL=""
ENV VITE_API_URL=$VITE_API_URL
RUN pnpm build

FROM caddy:2-alpine
COPY --from=build /app/dist /srv
