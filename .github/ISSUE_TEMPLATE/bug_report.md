---
name: Bug report
about: Create a report about something going wrong
title: ''
labels: ''
assignees: ''
type: Bug
body:
  - type: dropdown
    id: dist
    attributes:
      label: Distribution
      description: "How are you running the Application?"
      options:
        - Image from Dockerhub / GHCR
        - Image built from repository
        - Binary built from repository
        - Binary downloaded from GitHub releases
      validations:
        required: true
  - type: textarea
    id: main
    attributes:
      label: Description
      description: Describe the bug
    validations:
      required: true
  - type: checkboxes
    id: nosecurity
    attributes:
      description: "If your bug is security-relevant, please submit an advisory instead."
      options:
      - label: Not security-relevant
        required: true
---


