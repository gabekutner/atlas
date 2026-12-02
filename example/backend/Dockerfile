FROM node:24-slim

WORKDIR /example/backend
COPY package.json package-lock.json ./
RUN npm ci --omit=dev
COPY . .

USER node
EXPOSE 8090

CMD ["node", "index.ts"]
