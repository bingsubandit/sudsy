#!/usr/bin/env bash
# Fetches the pinned projects of the XSLT evidence (docs/ai/design/xslt.md) into
# tests/conformance/corpus/xslt/<repo> (gitignored): every .xsl and .xslt file of 41 public projects (stylesheet libraries, publishing
# toolchains, build tools, test data), chosen before any result was seen; `scripts/evidence_xslt.py` caps a project.
export TARBALL_LENIENT=1 TARBALL_OWNER=1
source "$(dirname "$0")/tarball-corpus.sh"
P='*.xsl *.xslt !*/node_modules/* !*/.git/*'
for line in \
  'docbook/xslt10-stylesheets efd62655c11cc8773708df7a843613fa1e932bf8 $P' \
  'docbook/xslTNG 339da6a19c48bb7d4cefeb16496c539b02de7377 $P' \
  'TEIC/Stylesheets 9fc6225425bab572899055c263493bb59d9f42c1 $P' \
  'Schematron/schematron 77dcd36c53d12ed786c144ece3b2af7694abdc56 $P' \
  'DITA-OT/dita-ot 4862b87e8b413c597198c6be2b8038ba9b18aa96 $P' \
  'oasis-tcs/dita 95a4f8bc1760dd25a5b1dfa34809aedc04a88291 $P' \
  'GNOME/yelp-xsl d183350ec6a3a55ddb45be7ba606233f38477172 $P' \
  'GNOME/libxslt 24ee4028314847b061c2a2a50919b36736828bea $P' \
  'GNOME/gtk-doc 67bf943c228cbc46ded9247c0e0246f04a1b7060 $P' \
  'LibreOffice/core 792fb5e709f6241d2a48f23e070412f47876a3f1 $P' \
  'apache/fop 8c1244295bfd4077fa1a0e0bf36123579774e340 $P' \
  'apache/ant e75209d539f7076223d8dbd5946fd0d403cf9a56 $P' \
  'apache/xalan-j 660e12dca29e28df9f3f9ebb7c19435bb16362f3 $P' \
  'apache/jmeter 9ebe3011cdb258864e0bcd0919b1418c50dce205 $P' \
  'apache/tomcat fe007d9944d3383d2032929e11e4e8561836e713 $P' \
  'xspec/xspec d95cfbc3283ecc668c0eeaa5faee85b3032c5e71 $P' \
  'usnistgov/OSCAL e061961c7702afeabffdf5e59894d35e748dade1 $P' \
  'ncbi/JATSPreviewStylesheets e4d6de77a8f4cf4bf21274067fea2ebbee0844b9 $P' \
  'HL7/CDA-core-xsl 22977c4c788cccfca2de542436180e77b7c3f56d $P' \
  'geonetwork/core-geonetwork c766f3f90029c8e01ef0afced7671ac4fe9eb010 $P' \
  'eXist-db/exist 05c270a132157dc9d7e7ab8a72dd1b6b7577a1bd $P' \
  'BaseXdb/basex 2e0c72ca63599a0484e857722566038cc01dff3c $P' \
  'nunit/nunit-console ad2f56f7b25f5366cb05f10922cd878f5cffa750 $P' \
  'systemd/systemd a28ccc33c51c9e2bc1d76eb4cf3053aeb0864252 $P' \
  'OpenSCAP/openscap 6805afb574f6adfc92ff203b1a524e8fb5b52455 $P' \
  'nmap/nmap c63df57f9d718538296e614b7852ff2905e5fa10 $P' \
  'wireshark/wireshark c15410fad8172e85c7d2243897f04977109beb65 $P' \
  'plutext/docx4j 3bd768f0275ceb109d0e494a4bcaf95d190b8b7e $P' \
  'spring-projects/spring-framework ee247528d86f68ec5bbd1c3321275e212e82731d $P' \
  'apache/camel 52c49bf90284059f96f9235cbcba9158d40317b6 $P' \
  'mono/mono 0f53e9e151d92944cacab3e24ac359410c606df6 $P' \
  'dotnet/docs 7cad2b7d7050c393cea215d7adcd0746cc7d6cd0 $P' \
  'dita-ot/docs d3d6f54ab4b7c1755a6d67bbaf1692826d59fc0d $P' \
  'ISO-TC211/XML a3a8440162c4ea48ae36f02df6cde47fbc523687 $P' \
  'apache/ofbiz-framework fd6884577e26b098604a30c1c80cb292915fcc9b $P' \
  'gradle/gradle d463f512057cce5ad128aa1ad66cbdd0158916b7 $P' \
  'JabRef/jabref 3f816fc8404e3b8e9085fad2d06607cdba56424a $P' \
  'zotero/zotero 452c299c3ec0e16debb8ad012461556933c7b67d $P' \
  'Saxonica/Saxon-CE b7a0ecf542f177c0669ac225741b4773d9066312 $P' \
  'dotnet/runtime 71225d206253ac8824f304b1f7c08b4cdfebc51a $P' \
  'microsoft/vstest 9b5dc68cd112d61fa019529a86ebdded37b78495 $P'; do
  fetch_tarballs xslt <<<"${line//\$P/$P}" || echo "no XSLT: ${line%% *}"
done
