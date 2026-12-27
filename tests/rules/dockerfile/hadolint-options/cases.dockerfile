FROM alpine:3.20
HEALTHCHECK CMD curl -f http://localhost/
#           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ json-cmd-entrypoint
RUN apt-get install -s curl
^^^^^^^^^^^^^^^^^^^^^^^^^^^ apt-get-yes
