import unittest

from src.greeting import greet


class GreetingTest(unittest.TestCase):
    def test_the_name_is_in_the_greeting(self):
        self.assertEqual(greet("Ada"), "Hello Ada")
