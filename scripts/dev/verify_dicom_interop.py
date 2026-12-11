#!/usr/bin/env python3
"""Run independent checks for synthetic DICOM media.

Parameters
----------
None

Returns
-------
None
"""

from __future__ import annotations

import argparse
from pathlib import Path

from pydicom import dcmread
from pydicom.dataset import Dataset
from pydicom.fileset import DIRECTORY_RECORDERS, FileSet


def verify_dicomdir(fixtures: Path) -> None:
    """Read a generated DICOMDIR and its referenced instance.

    Parameters
    ----------
    fixtures : Path
        Root directory containing the exported synthetic fixtures.

    Returns
    -------
    None

    Raises
    ------
    AssertionError
        If the index, instance count, or synthetic identifiers are incorrect.
    """
    dicomdir = fixtures / "dicomdir" / "DICOMDIR"
    fileset = FileSet(dicomdir)
    assert len(fileset) == 1, f"attesa una sola istanza, trovate {len(fileset)}"
    instance = next(iter(fileset)).load()
    assert str(instance.PatientID) == "synthetic-patient"
    assert str(instance.SOPInstanceUID) == "1.2.826.0.1.3680043.10.999.2"


def verify_encapsulated_document(fixtures: Path) -> None:
    """Check retained bytes and the reader's required encapsulated-document field.

    Parameters
    ----------
    fixtures : Path
        Root directory containing the exported synthetic fixtures.

    Returns
    -------
    None

    Raises
    ------
    AssertionError
        If copied bytes, generated media, or the required-field check differ
        from the expected synthetic case.
    """
    instance_path = fixtures / "encapsulated-doc.dcm"
    copied_path = fixtures / "encapsulated-doc-media" / "encapsulated.dcm"
    assert instance_path.read_bytes() == copied_path.read_bytes()
    assert not (fixtures / "encapsulated-doc-media" / "DICOMDIR").exists()
    dataset = dcmread(instance_path)
    assert "MIMETypeOfEncapsulatedDocument" not in dataset
    try:
        DIRECTORY_RECORDERS["ENCAP DOC"](dataset)
    except ValueError as error:
        assert "MIME Type of Encapsulated Document" in str(error), str(error)
    else:
        raise AssertionError("il recorder ha accettato il MIME type mancante")


def verify_study_record_requirements() -> None:
    """Check the file-set reader's STUDY recorder behavior.

    Parameters
    ----------
    None

    Returns
    -------
    None

    Raises
    ------
    AssertionError
        If a valid record is rejected or a record missing a required field is
        accepted.
    """
    valid = Dataset()
    valid.StudyDate = "20260101"
    valid.StudyTime = "000000"
    valid.StudyID = "1"
    DIRECTORY_RECORDERS["STUDY"](valid)

    missing_time = Dataset()
    missing_time.StudyDate = "20260101"
    missing_time.StudyID = "1"
    try:
        DIRECTORY_RECORDERS["STUDY"](missing_time)
    except ValueError:
        pass
    else:
        raise AssertionError("il recorder ha accettato StudyTime mancante")


def main() -> None:
    """Parse fixture location and run all independent checks.

    Parameters
    ----------
    None

    Returns
    -------
    None
    """
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", required=True, type=Path)
    args = parser.parse_args()
    if not (args.fixtures / "dicomdir").is_dir():
        parser.error("fixture DICOMDIR assente: eseguire prima i test Rust indicati")
    if not (args.fixtures / "encapsulated-doc.dcm").is_file():
        parser.error("fixture documento encapsulated assente: eseguire prima i test Rust indicati")
    verify_dicomdir(args.fixtures)
    verify_encapsulated_document(args.fixtures)
    verify_study_record_requirements()
    print("Controlli DICOM indipendenti superati.")


if __name__ == "__main__":
    main()
