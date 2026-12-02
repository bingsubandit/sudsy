FROM alpine:3.20
HEALTHCHECK CMD curl -f http://localhost/
COPY a b \
  /dest/
COPY a b \
^ copy-many-needs-directory
  /dest
ENV GOPRIVATE='github.com/x/*'
ENV A=1 GOPRIVATE=x
ARG GOPRIVATE
RUN apt-get install -s curl
RUN apt-get install --dry-run curl
RUN apt-get install curl
^^^^^^^^^^^^^^^^^^^^^^^^ apt-get-yes
