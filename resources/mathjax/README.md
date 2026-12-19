# MathJax 3.2.2

SciDraw uses the MathJax Consortium's unmodified `es5/tex-svg.js` from
[mathjax 3.2.2](https://registry.npmjs.org/mathjax/-/mathjax-3.2.2.tgz).
The [Apache 2.0 license](LICENSE) is copied from the same package.
[Upstream sources](https://github.com/mathjax/MathJax-src/tree/3.2.2) are maintained by the MathJax project.

The desktop build includes the file as `editor/tex-svg.js`. SciDraw loads
it locally when an equation first needs typesetting. Existing equations
display and export using their embedded vector data even before that point.

- npm archive integrity `sha512-Bt+SSVU8eBG27zChVewOicYs7Xsdt40qm4+UpHyX7k0/O9NliPc+x77k1/FEsPsjKPZGJvtRZM1vO+geW0OhGw==`
- `tex-svg.js` SHA-256 `d4295dc33744836935c1399feece5159577b34c5c8ffb9f1c6324cd82e03a882`

