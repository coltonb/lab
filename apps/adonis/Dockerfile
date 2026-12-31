# Build from the repo root, where the lock file is:
#   docker build -f apps/adonis/Dockerfile .
FROM node:26-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS build
# The same pnpm as in aqua.yaml; policy/ compares them. The image brings
# Node, so --no-runtime, and `run` must not install again.
ENV pnpm_config_verify_deps_before_run=false
RUN npm install --global pnpm@12.31.0
WORKDIR /repo
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/adonis/package.json apps/adonis/
RUN pnpm install --frozen-lockfile --no-runtime --filter adonis
COPY tsconfig.base.json ./
COPY apps/adonis/tsconfig.json apps/adonis/
COPY apps/adonis/src apps/adonis/src
COPY apps/adonis/drizzle apps/adonis/drizzle
RUN pnpm --filter adonis run build && pnpm --filter adonis --prod --no-runtime deploy /out

FROM node:26-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33
ENV NODE_ENV=production
WORKDIR /app
COPY --from=build /out/package.json ./
COPY --from=build /out/node_modules ./node_modules
COPY --from=build /repo/apps/adonis/dist ./dist
COPY --from=build /repo/apps/adonis/drizzle ./drizzle
# The game's database, on a volume, which starts with this directory's owner.
ENV ADONIS_DB=/data/adonis.db
RUN mkdir /data && chown node:node /data
USER node
# The bot touches /tmp/heartbeat every 15s while connected to Discord.
HEALTHCHECK --interval=15s --timeout=5s --start-period=30s --retries=3 \
  CMD test $(($(date +%s) - $(stat -c %Y /tmp/heartbeat))) -lt 60
CMD ["node", "dist/index.js"]
