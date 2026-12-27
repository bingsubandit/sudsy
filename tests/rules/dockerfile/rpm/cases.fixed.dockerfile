FROM fedora:40
RUN yum install -y curl
RUN yum install -y curl-7.0 && yum clean all
RUN yum install -y curl-7.0 && rm -rf /var/cache/yum/*
RUN yum install -y nginx-1.2 && yum clean all
RUN dnf install -y curl
RUN dnf install -y curl-7.0
RUN dnf install -y curl-7.0 && dnf clean all
RUN microdnf install -y curl-7.0
RUN dnf install -y ./a.rpm && dnf clean all
RUN zypper install -y curl
RUN zypper install -y curl=7.0 && zypper clean
RUN zypper install -y curl
RUN zypper dist-upgrade
RUN zypper -n in curl=1 && zypper cc
RUN zypper si curl
