FROM alpine:latest
FROM --platform=linux/amd64 alpine:3
FROM --platform=$TARGETPLATFORM alpine:3
FROM --platform=$BUILDPLATFORM alpine:3 AS scratch
FROM alpine:3@sha256:abc
WORKDIR app
WORKDIR /app
WORKDIR $HOME
EXPOSE 8080 70000
EXPOSE 80/tcp 443
CMD ["node", "server.js"]
CMD ["node", "server.js"]
ENTRYPOINT ["/run.sh"]
ENTRYPOINT ["/bin/sh", "-c", "cd /app && ./run.sh \"$X\""]
ONBUILD CMD echo hi
ONBUILD ONBUILD RUN x
ONBUILD MAINTAINER x
LABEL maintainer="a@b.c"
COPY --from=0 / /
COPY a b /dest/
COPY a b /dest/
COPY a /dest
ADD app.js /app/
ADD app.tar.gz /app/
ADD https://example.com/f /app/
USER app
USER 1000:1000
USER $UID
ENV DB_PASSWORD=x
ENV A=1 NPM_TOKEN=y
ARG GITHUB_TOKEN
ARG VERSION=1
ARG USERNAME=vscode
ENV AWS_ACCESS_KEY_ID=x
