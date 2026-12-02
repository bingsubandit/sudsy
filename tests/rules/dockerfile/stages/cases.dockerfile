FROM alpine
^^^^^^^^^^^ untagged-base-image
FROM alpine:3 AS build
FROM build
FROM scratch
FROM alpine:3 AS build
^^^^^^^^^^^^^^^^^^^^^^ duplicate-stage-name
FROM $BASE
FROM alpine:3 AS Build
^^^^^^^^^^^^^^^^^^^^^^ duplicate-stage-name
FROM BUILD
FROM localhost:5000/img
^^^^^^^^^^^^^^^^^^^^^^^ untagged-base-image
FROM localhost:5000/img:1
FROM alpine@sha256:abc
USER root
USER app
USER 0:0
^^^^^^^^ last-user-not-root
COPY --from=build /a /b
COPY --from=nope /a /b
^^^^^^^^^^^^^^^^^^^^^^ copy-from-unknown-stage
COPY --from=BUILD /a /b
COPY --from=0 /a /b
COPY --from=99 /a /b
^^^^^^^^^^^^^^^^^^^^ copy-from-unknown-stage
COPY --from=alpine:3 /a /b
COPY --from=owner/img /a /b
COPY --from=img@sha256:abc /a /b
CMD ["a"]
CMD ["b"]
^^^^^^^^^ single-cmd
ENTRYPOINT ["a"]
ENTRYPOINT ["b"]
^^^^^^^^^^^^^^^^ single-entrypoint
HEALTHCHECK CMD a
HEALTHCHECK CMD b
^^^^^^^^^^^^^^^^^ single-healthcheck
FROM alpine:3 AS last
COPY --from=LAST /a /b
^^^^^^^^^^^^^^^^^^^^^^ copy-from-own-stage
USER app
CMD ["a"]
USER root
^^^^^^^^^ last-user-not-root
