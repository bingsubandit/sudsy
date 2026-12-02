FROM alpine
FROM alpine:3 AS build
FROM build
FROM scratch
FROM alpine:3 AS build
FROM $BASE
FROM alpine:3 AS Build
FROM BUILD
FROM localhost:5000/img
FROM localhost:5000/img:1
FROM alpine@sha256:abc
USER root
USER app
USER 0:0
COPY --from=build /a /b
COPY --from=nope /a /b
COPY --from=BUILD /a /b
COPY --from=0 /a /b
COPY --from=99 /a /b
COPY --from=alpine:3 /a /b
COPY --from=owner/img /a /b
COPY --from=img@sha256:abc /a /b
CMD ["b"]
ENTRYPOINT ["b"]
HEALTHCHECK CMD b
FROM alpine:3 AS last
COPY --from=LAST /a /b
USER app
CMD ["a"]
USER root
