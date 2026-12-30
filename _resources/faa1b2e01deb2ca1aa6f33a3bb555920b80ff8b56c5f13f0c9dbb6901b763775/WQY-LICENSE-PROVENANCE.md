# WenQuanYi Micro Hei Notices

The name table of the font identifies **WenQuanYi Micro Hei, Version 0.2.0-beta**,
with these embedded copyright notices:

> Digitized data copyright © 2007, Google Corporation.
> Copyright © 2008-2009 WenQuanYi Board of Trustees (http://wenq.org/) and Qianqian Fang

The accompanying WQY-LICENSE-* texts are byte-for-byte copies from the upstream
0.2.0-beta source archive distributed by Debian:

https://deb.debian.org/debian/pool/main/f/fonts-wqy-microhei/fonts-wqy-microhei_0.2.0-beta.orig.tar.gz

Archive SHA-256: `2802ac8023aa36a66ea6e7445854e3a078d377ffff42169341bd237871f7213e`.
Its README declares Apache 2.0 or GPL v3 with the font-embedding exception in
Appendix B. AUTHORS preserves the upstream contributor and inherited-font notices.
Both license alternatives are retained; this document does not change their terms.

| File | SHA-256 |
| --- | --- |
| WQY-LICENSE-Apache2.txt | `1c19d8eb506a0e9d501d882fc9fe94eca99bc7b2f69f5e64fa79b7ec48cee54d` |
| WQY-LICENSE-GPLv3.txt | `8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903` |
| WQY-LICENSE-README.txt | `9b1f9a3d90f88041387700498296fc89d6d600d0ebc9b6258c119dd192eaf6b9` |
| WQY-LICENSE-AUTHORS.txt | `e980452a04c9e9dd7d6f0d8f72dd4c960f312207d64b849b73347beb02b9c3fa` |

## What the game ships

`wqy-microhei-ui.ttf` holds the signs that the game uses, and `../names/wqy-microhei-names.ttf` the common ones for the
names of players. Both are taken from the first face of the collection in that archive by `scripts/subset_font.sh` with
fontTools 4.61.1. This is a documented modification of the font and changes nothing about its licences: keep these
notices and both licence texts with every copy.
