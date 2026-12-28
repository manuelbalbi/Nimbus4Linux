%global modname nimbus4linux

Name:           nimbus4linux
# Deve corrispondere a Cargo.toml e kernel/dkms.conf.
Version:        0.2.4
Release:        1%{?dist}
Summary:        HID kernel driver for the SteelSeries Nimbus controller
License:        BSD-3-Clause
URL:            https://github.com/manuelbalbi/Nimbus4Linux
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz
BuildArch:      noarch
Requires:       dkms
Requires(post): dkms
Requires(preun): dkms

%description
Turns the SteelSeries Nimbus (MFi, Bluetooth) into a normal gamepad on
Linux through a small HID kernel driver distributed with DKMS. The driver
binds to the device (so hid-generic never creates the physical input
node), fixes d-pad, menu button and right-stick mappings and names the
device "Steelseries Nimbus".

It also installs the udev rules, the SDL controller mapping and the
project icons.

%prep
%setup -q -n Nimbus4Linux-%{version}

%build
# Il modulo viene compilato da DKMS sulla macchina di destinazione.

%install
install -d %{buildroot}/usr/src/%{modname}-%{version}
install -m644 kernel/nimbus4linux_hid.c %{buildroot}/usr/src/%{modname}-%{version}/
install -m644 kernel/Makefile %{buildroot}/usr/src/%{modname}-%{version}/
install -m644 kernel/dkms.conf %{buildroot}/usr/src/%{modname}-%{version}/

install -Dm644 udev/99-nimbus4linux.rules %{buildroot}/usr/lib/udev/rules.d/99-nimbus4linux.rules
install -Dm644 packaging/50-nimbus4linux.conf %{buildroot}/usr/lib/environment.d/50-nimbus4linux.conf

for size in 16 22 24 32 48 64 128 256; do
  install -Dm644 assets/nimbus4linux-$size.png \
    %{buildroot}/usr/share/icons/hicolor/${size}x${size}/apps/nimbus4linux.png
done

%post
dkms add -m %{modname} -v %{version} || :
dkms build -m %{modname} -v %{version} || :
dkms install -m %{modname} -v %{version} || :
echo "Nimbus4Linux: riavvia (o riconnetti il controller) per agganciare il driver."

%preun
if [ $1 -eq 0 ]; then
    dkms remove -m %{modname} -v %{version} --all || :
fi

%files
/usr/src/%{modname}-%{version}
/usr/lib/udev/rules.d/99-nimbus4linux.rules
/usr/lib/environment.d/50-nimbus4linux.conf
/usr/share/icons/hicolor/*/apps/nimbus4linux.png

%changelog
* Mon Dec 28 2026 Manuel Balbi <manuel.balbi@icloud.com> - 0.2.4-1
- Revisione con assistenza AI su richiesta dell'autore: fix parser descriptor
  (long item), errori fatali nel loop HID, limiti restart systemd, pid file
  fuori da /tmp, warning tray una sola volta.

* Fri Dec 18 2026 Manuel Balbi <manuel.balbi@icloud.com> - 0.2.3-1
- USB Nimbus nascosto dal driver e tray icon.

* Fri Dec 18 2026 Manuel Balbi <manuel.balbi@icloud.com> - 0.2.1-1
- Release 0.2.1: riferimenti interni allineati.

* Fri Dec 18 2026 Manuel Balbi <manuel.balbi@icloud.com> - 0.2.0-1
- Initial RPM packaging.
