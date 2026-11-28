import click
from click.testing import CliRunner
from click.utils import abort_with


def test_abort_with():
    @click.command()
    def cli():
        abort_with("bad input", 3)

    result = CliRunner().invoke(cli)
    assert result.exit_code == 3
    assert "bad input" in result.stderr
