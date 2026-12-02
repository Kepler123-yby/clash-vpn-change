%global debug_package %{nil}

Name:           vpn-change
Version:        %{app_version}
Release:        1
Summary:        Region-filtered proxy selection for Clash and Maomaoyun
License:        MIT
Source0:        vpn-change
Source1:        LICENSE
Source2:        config.example.json
Obsoletes:      clash-vpn-change < %{version}-%{release}

%description
Select proxies by region and measured latency in Clash or by traffic
multiplier and measured latency in the Maomaoyun Linux client.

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
