FROM alpine:3.20
HEALTHCHECK CMD ["curl", "-f", "http://localhost/"]
RUN apt-get install -y -s curl
