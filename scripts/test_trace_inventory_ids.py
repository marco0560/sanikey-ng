"""Verify deterministic merging of trace identifiers and review records."""

import unittest
from scripts.trace_inventory_ids import merge_inventory


class MergeInventoryTests(unittest.TestCase):
    """Check preservation and rejection of inconsistent legacy records."""

    def setUp(self) -> None:
        """Prepare two IDs, including one without a review.

        Parameters
        ----------
        None
            Uses the test instance.

        Returns
        -------
        None
            Updates or checks the fixture.
        """
        shared = {"file": "src/example.rs", "scope": "", "kind": "function",
                  "conditions": [], "occurrence": 0}
        self.ids = {"schema": 1, "next_id": 3, "entries": [
            {**shared, "id": "T000001", "name": "first"},
            {**shared, "id": "T000002", "name": "retired"}]}
        self.reviews = {"schema": 3, "reviews": [
            {"id": "T000001", "status": "covered", "evidence": "synthetic", "extra": 7}]}

    def test_preserves_every_entry_and_review_field(self) -> None:
        """Preserve review metadata and leave both source objects unchanged.

        Parameters
        ----------
        None
            Uses the test instance.

        Returns
        -------
        None
            Updates or checks the fixture.
        """
        result = merge_inventory(self.ids, self.reviews)
        self.assertEqual(result["entries"][0]["review"],
                         {"status": "covered", "evidence": "synthetic", "extra": 7})
        self.assertEqual(result["entries"][1], self.ids["entries"][1])
        self.assertNotIn("review", self.ids["entries"][0])
        self.assertEqual(result, merge_inventory(self.ids, self.reviews))

    def test_rejects_duplicate_and_unknown_review_ids(self) -> None:
        """Reject ambiguous IDs and reviews that cannot be joined.

        Parameters
        ----------
        None
            Uses the test instance.

        Returns
        -------
        None
            Updates or checks the fixture.
        """
        duplicate = {"schema": 1, "next_id": 3, "entries": self.ids["entries"] * 2}
        with self.assertRaises(ValueError):
            merge_inventory(duplicate, self.reviews)
        for reviews in ([self.reviews["reviews"][0]] * 2, [{"id": "T999999"}]):
            with self.assertRaises(ValueError):
                merge_inventory(self.ids, {"schema": 3, "reviews": reviews})


if __name__ == "__main__":
    unittest.main()
