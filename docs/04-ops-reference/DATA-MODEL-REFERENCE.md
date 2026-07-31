# Data Model Reference

## Purpose
This document summarizes the canonical data shapes used across the family.

## CKAN generic models
- Package
- Resource
- Organization
- Group
- Tag
- DatastoreSearchResult
- DatastoreField

## INS models
- StatisticalCube
- DimensionElement
- Observation
- Coverage
- Attribution
- DataResponse

## Domain-normalized models
- ClimateObservation
- CropProductionRecord
- WaterResourceRecord
- TransportStop
- CollectiveTaxiLine
- CulturalInstitution
- CulturalEvent
- OpenDataFile
- InventoryEntry
- EnergyBalanceRecord
- MiningProductionRecord
- UsefulAddress

## Normalization principle
Keep raw source fields available in generic payloads, and expose normalized fields only after mapping is confirmed.
