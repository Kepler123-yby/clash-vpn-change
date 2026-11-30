%global debug_package %{nil}

Name:           clash-vpn-change
Version:        %{app_version}
Release:        1
Summary:        Region-filtered proxy selection for Mihomo
License:        MIT
Requires:       /bin/bash
Source0:        clash-vpn-change
Source1:        LICENSE
Source2:        config.example.json

%description
Select the lowest-latency proxy from one or more providers in a running
Mihomo instance, optionally restricting candidates by country or region.

%install
install -Dpm 0755 %{SOURCE0} %{buildroot}%{_bindir}/%{name}
install -Dpm 0644 %{SOURCE1} %{buildroot}%{_licensedir}/%{name}/LICENSE
install -Dpm 0644 %{SOURCE2} %{buildroot}%{_docdir}/%{name}/config.example.json

%files
%{_bindir}/%{name}
%dir %{_licensedir}/%{name}
%license %{_licensedir}/%{name}/LICENSE
%dir %{_docdir}/%{name}
%doc %{_docdir}/%{name}/config.example.json
