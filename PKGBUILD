# Maintainer: Launchkey Contributors
pkgname=launchkey
pkgver=0.1.0
pkgrel=1
pkgdesc="Sub-10ms TUI floating popup application launcher"
arch=('x86_64' 'aarch64')
license=('MIT')
depends=('gcc-libs')
makedepends=('cargo')
optdepends=(
  'foot: lightweight Wayland terminal for floating popup'
  'wl-clipboard: copy calculator results on Wayland'
)
source=("$pkgname-$pkgver.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$pkgname-$pkgver"
  cargo build --release --locked
}

package() {
  cd "$pkgname-$pkgver"
  install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
