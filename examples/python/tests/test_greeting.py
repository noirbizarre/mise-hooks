from greeting import greet


def test_the_name_is_in_the_greeting() -> None:
    assert greet("Ada") == "Hello Ada"
