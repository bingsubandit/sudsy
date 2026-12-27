FROM debian:12
RUN apt-get update && apt-get install -y curl
RUN apt-get install -y curl=7.88 wget=1.21
RUN apt-get install -y --no-install-recommends curl
RUN apt-get install -qq -y -t stable curl=7.88
RUN apt-get -y install foo/stable
RUN apt-get install -yq ./a.deb
RUN apt-get install --yes \
    curl \
    git
RUN apt-get update

# a blank line or a comment before an instruction does not hide it
RUN apt-get install -y curl=7.88

RUN echo "apt-get install" && apt-get install -y --no-install-recommends curl=1
RUN apt-get install -y --no-install-recommends curl=1 && apt-get install -y --no-install-recommends git=1
RUN true && \
    # apt-get install
    apt-get install -y --no-install-recommends curl=1
