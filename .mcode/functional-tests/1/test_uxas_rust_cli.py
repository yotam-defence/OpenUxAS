import glob, os, subprocess, xml.etree.ElementTree as ET
import pytest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
BIN = os.path.join(ROOT, "src", "rust", "target", "debug", "uxas-rust")
CFGS = sorted(glob.glob(os.path.join(ROOT, "examples", "*", "cfg*.xml")))


def run(*args, cwd=None):
    return subprocess.run([BIN, *args], capture_output=True, text=True, timeout=60, cwd=cwd)


def expected_services(cfg):
    root = ET.parse(cfg).getroot()
    return [dict(s.attrib) for s in root.iter("Service")]


def launched(stdout):
    return [l[len("Would launch "):].split(" (")[0] for l in stdout.splitlines() if l.startswith("Would launch ")]


def test_version():
    r = run("--version")
    assert r.returncode == 0 and r.stdout.startswith("uxas-rust ")


def test_help():
    r = run("--help")
    assert r.returncode == 0
    assert "--dry-run" in r.stdout and "cfgPath" in r.stdout


def test_no_args_prints_help_exit0():
    # Ada: Display_Help and return normally
    r = run()
    assert r.returncode == 0 and "Usage" in r.stdout


def test_unknown_option_nonzero():
    assert run("--bogus").returncode != 0


def test_missing_file_nonzero():
    r = run("-cfgPath", "/nonexistent/cfg.xml", "--dry-run")
    assert r.returncode != 0
    assert "Could not load base XML file '/nonexistent/cfg.xml'" in r.stdout


def test_malformed_xml_nonzero(tmp_path):
    p = tmp_path / "bad.xml"
    p.write_text("<UxAS><Service Type=")
    r = run("-cfgPath", str(p), "--dry-run")
    assert r.returncode != 0
    assert "Could not load base XML file" in r.stdout


def test_cfgpath_equals_and_double_dash_forms():
    cfg = CFGS[0]
    for args in (["-cfgPath=" + cfg], ["--cfgPath", cfg], ["-cfgPath" + cfg]):
        r = run(*args, "--dry-run")
        assert r.returncode == 0, args
        assert "Dry run complete" in r.stdout


@pytest.mark.parametrize("cfg", CFGS, ids=lambda c: os.path.relpath(c, ROOT))
def test_dry_run_example_matches_xml(cfg):
    r = run("-cfgPath", cfg, "--dry-run")
    assert r.returncode == 0, r.stdout + r.stderr
    exp = expected_services(cfg)
    assert launched(r.stdout) == [s["Type"] for s in exp]
    assert f"Dry run complete: {len(exp)} service(s)" in r.stdout
    # attributes echoed
    for line, s in zip([l for l in r.stdout.splitlines() if l.startswith("Would launch")], exp):
        for k, v in s.items():
            if k != "Type":
                assert f'{k}="{v}"' in line


@pytest.mark.parametrize("cfg", CFGS, ids=lambda c: os.path.relpath(c, ROOT))
def test_bridge_addresses_match_ada_semantics(cfg):
    r = run("-cfgPath", cfg, "--dry-run")
    bridges = [b for b in ET.parse(cfg).getroot().iter("Bridge")
               if b.get("Type") == "LmcpObjectNetworkPublishPullBridge"]
    if bridges:
        assert f'Found bridge addressPUB:  "{bridges[0].get("AddressPUB")}"' in r.stdout
        assert f'Found bridge addressPULL: "{bridges[0].get("AddressPULL")}"' in r.stdout


def test_non_dry_run_without_bridge_fails_like_ada():
    cfg = os.path.join(ROOT, "examples", "01_HelloWorld", "cfg_HelloWorld.xml")
    r = run("-cfgPath", cfg)
    assert r.returncode != 0
    assert "Could not get bridge's two TCP addresses from XML file" in r.stdout


def test_non_dry_run_with_services_reports_unported():
    cfg = os.path.join(ROOT, "examples", "02a_Ada_WaterwaySearch", "cfg_ada.xml")
    r = run("-cfgPath", cfg)
    assert r.returncode != 0
    assert "Could not Instantiate_Service for AutomationRequestValidatorService" in r.stdout
